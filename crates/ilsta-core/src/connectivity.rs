//! Bounded execution of an explicitly requested network operation.
//! The caller owns TLS, proxy configuration, endpoint trust and data consent.
//! This module never opens a socket or chooses a different data recipient.
use std::future::Future;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::sync::watch;

#[derive(Clone, Copy, Debug)]
pub struct RetryPolicy {
    pub attempts: u8,
    pub timeout: Duration,
    pub initial_delay: Duration,
    pub max_delay: Duration,
    pub failure_threshold: u8,
    pub cooldown: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            attempts: 3,
            timeout: Duration::from_secs(8),
            initial_delay: Duration::from_millis(250),
            max_delay: Duration::from_secs(4),
            failure_threshold: 3,
            cooldown: Duration::from_secs(30),
        }
    }
}

impl RetryPolicy {
    pub fn validate(self) -> bool {
        (1..=5).contains(&self.attempts)
            && !self.timeout.is_zero()
            && self.timeout <= Duration::from_secs(60)
            && !self.initial_delay.is_zero()
            && self.max_delay >= self.initial_delay
            && self.max_delay <= Duration::from_secs(30)
            && (1..=10).contains(&self.failure_threshold)
            && self.cooldown >= Duration::from_secs(1)
            && self.cooldown <= Duration::from_secs(300)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Retryable,
    TimedOut,
    Permanent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkError {
    InvalidPolicy,
    Cancelled,
    TimedOut,
    CircuitOpen,
    Failed(Failure),
}

#[derive(Default)]
struct Breaker {
    failures: u8,
    open_until: Option<Instant>,
    probe_active: bool,
}

/// Construct one engine per approved endpoint. This does not decide which
/// provider receives a user's data and never retries permanent failures.
pub struct ConnectivityEngine {
    policy: RetryPolicy,
    breaker: Mutex<Breaker>,
}

struct Permit<'a> {
    engine: &'a ConnectivityEngine,
    active: bool,
}
impl Permit<'_> {
    fn complete(&mut self, success: bool, failed: bool) {
        self.engine.finish(success, failed);
        self.active = false;
    }
}
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        // A dropped request (for example, when a window closes) releases the
        // half-open probe without marking a healthy endpoint as failed.
        if self.active {
            self.engine.finish(false, false);
        }
    }
}

async fn wait_for_cancel(cancel: &mut watch::Receiver<bool>) {
    loop {
        if *cancel.borrow() || cancel.changed().await.is_err() {
            return;
        }
    }
}

impl ConnectivityEngine {
    pub fn new(policy: RetryPolicy) -> Result<Self, NetworkError> {
        if !policy.validate() {
            return Err(NetworkError::InvalidPolicy);
        }
        Ok(Self {
            policy,
            breaker: Mutex::new(Breaker::default()),
        })
    }

    fn begin(&self) -> Result<(), NetworkError> {
        let mut state = self.breaker.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(until) = state.open_until {
            if Instant::now() < until || state.probe_active {
                return Err(NetworkError::CircuitOpen);
            }
            state.probe_active = true;
        }
        Ok(())
    }

    fn finish(&self, success: bool, failed: bool) {
        let mut state = self.breaker.lock().unwrap_or_else(|e| e.into_inner());
        if success {
            *state = Breaker::default();
        } else if failed {
            state.failures = state.failures.saturating_add(1);
            if state.failures >= self.policy.failure_threshold || state.probe_active {
                state.open_until = Some(Instant::now() + self.policy.cooldown);
            }
            state.probe_active = false;
        } else {
            // A user cancellation must not poison an endpoint's health.
            state.probe_active = false;
        }
    }

    /// `cancel` is owned by the caller; sending `true` cancels a running
    /// request, its timeout, and its retry delay. Dropping the returned future
    /// cancels the transport future; no detached work is spawned here.
    pub async fn run<T, F, Fut>(
        &self,
        cancel: watch::Receiver<bool>,
        mut operation: F,
    ) -> Result<T, NetworkError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, Failure>>,
    {
        self.run_detailed(cancel, || {
            let future = operation();
            async move { future.await.map_err(|kind| (kind, ())) }
        })
        .await
        .map_err(|(error, _)| error)
    }

    /// Carries the last transport error to the caller while retaining the
    /// same cancellation, retry and breaker behavior as `run`.
    pub async fn run_detailed<T, E, F, Fut>(
        &self,
        mut cancel: watch::Receiver<bool>,
        mut operation: F,
    ) -> Result<T, (NetworkError, Option<E>)>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, (Failure, E)>>,
    {
        if *cancel.borrow() {
            return Err((NetworkError::Cancelled, None));
        }
        self.begin().map_err(|error| (error, None))?;
        let mut permit = Permit {
            engine: self,
            active: true,
        };
        let mut delay = self.policy.initial_delay;
        for attempt in 0..self.policy.attempts {
            let request = tokio::time::timeout(self.policy.timeout, operation());
            let result = tokio::select! {
                biased;
                _ = wait_for_cancel(&mut cancel) => return Err((NetworkError::Cancelled, None)),
                result = request => result,
            };
            match result {
                Ok(Ok(value)) => {
                    permit.complete(true, false);
                    return Ok(value);
                }
                Ok(Err((Failure::Permanent, detail))) => {
                    permit.complete(false, false);
                    return Err((NetworkError::Failed(Failure::Permanent), Some(detail)));
                }
                other => {
                    let timed_out =
                        other.is_err() || matches!(&other, Ok(Err((Failure::TimedOut, _))));
                    let detail = other.ok().and_then(Result::err).map(|(_, detail)| detail);
                    let error = if timed_out {
                        NetworkError::TimedOut
                    } else {
                        NetworkError::Failed(Failure::Retryable)
                    };
                    if attempt + 1 == self.policy.attempts {
                        permit.complete(false, true);
                        return Err((error, detail));
                    }
                }
            }
            tokio::select! {
                biased;
                _ = wait_for_cancel(&mut cancel) => return Err((NetworkError::Cancelled, None)),
                _ = tokio::time::sleep(delay) => {}
            }
            delay = delay.saturating_mul(2).min(self.policy.max_delay);
        }
        unreachable!("bounded attempts always return")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn quick() -> RetryPolicy {
        RetryPolicy {
            attempts: 2,
            timeout: Duration::from_millis(15),
            initial_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(2),
            failure_threshold: 1,
            cooldown: Duration::from_secs(1),
        }
    }

    #[tokio::test]
    async fn retries_then_opens_and_recovers_after_cooldown() {
        let engine = ConnectivityEngine::new(quick()).unwrap();
        let (_tx, rx) = watch::channel(false);
        let calls = AtomicUsize::new(0);
        assert_eq!(
            engine
                .run(rx.clone(), || {
                    calls.fetch_add(1, Ordering::SeqCst);
                    async { Err::<(), _>(Failure::Retryable) }
                })
                .await,
            Err(NetworkError::Failed(Failure::Retryable))
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(
            engine
                .run(rx.clone(), || async { Ok::<_, Failure>(()) })
                .await,
            Err(NetworkError::CircuitOpen)
        );
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(
            engine.run(rx, || async { Ok::<_, Failure>(7) }).await,
            Ok(7)
        );
    }

    #[tokio::test]
    async fn cancels_inflight_without_breaking_next_request() {
        let engine = ConnectivityEngine::new(quick()).unwrap();
        let (tx, rx) = watch::channel(false);
        let cancelled = async {
            tokio::time::sleep(Duration::from_millis(1)).await;
            tx.send(true).unwrap();
        };
        let request = engine.run(rx, || async {
            tokio::time::sleep(Duration::from_secs(2)).await;
            Ok::<_, Failure>(())
        });
        let (result, _) = tokio::join!(request, cancelled);
        assert_eq!(result, Err(NetworkError::Cancelled));
        let (_tx, rx) = watch::channel(false);
        assert_eq!(
            engine.run(rx, || async { Ok::<_, Failure>(1) }).await,
            Ok(1)
        );
    }

    #[tokio::test]
    async fn timeout_and_permanent_failure_are_distinct() {
        let engine = ConnectivityEngine::new(quick()).unwrap();
        let (_tx, rx) = watch::channel(false);
        assert_eq!(
            engine
                .run(rx.clone(), || async {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    Ok::<_, Failure>(())
                })
                .await,
            Err(NetworkError::TimedOut)
        );
        let second = ConnectivityEngine::new(quick()).unwrap();
        assert_eq!(
            second
                .run(rx, || async { Err::<(), _>(Failure::Permanent) })
                .await,
            Err(NetworkError::Failed(Failure::Permanent))
        );
    }

    #[tokio::test]
    async fn dropped_half_open_probe_releases_the_next_probe() {
        let engine = ConnectivityEngine::new(RetryPolicy {
            timeout: Duration::from_secs(2),
            ..quick()
        })
        .unwrap();
        let (_tx, rx) = watch::channel(false);
        assert_eq!(
            engine
                .run(rx.clone(), || async { Err::<(), _>(Failure::Retryable) })
                .await,
            Err(NetworkError::Failed(Failure::Retryable))
        );
        tokio::time::sleep(Duration::from_secs(1)).await;
        let mut pending = Box::pin(engine.run(rx.clone(), || async {
            std::future::pending::<Result<(), Failure>>().await
        }));
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(2)) => {}
            result = &mut pending => panic!("probe returned unexpectedly: {result:?}"),
        }
        drop(pending);
        assert_eq!(
            engine.run(rx, || async { Ok::<_, Failure>(7) }).await,
            Ok(7)
        );
    }
}
