use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{mpsc, oneshot, watch, Mutex};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{sleep_until, timeout, Instant};

use crate::error::{CoreError, ErrorHandler};
use crate::event_bus::{CoreEvent, EventBus};
use crate::resource::{ResourceManager, TaskReservation};
use crate::state::StateManager;

type TaskFuture = Pin<Box<dyn Future<Output = Result<(), CoreError>> + Send>>;
type TaskJob = Box<dyn FnOnce(TaskContext) -> TaskFuture + Send>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskPriority {
    Interactive,
    Normal,
    Background,
}

impl TaskPriority {
    const fn index(self) -> usize {
        match self {
            Self::Interactive => 0,
            Self::Normal => 1,
            Self::Background => 2,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TaskSpec {
    pub priority: TaskPriority,
    pub timeout: Duration,
    /// Declared reservation, not a measurement or hard OS memory limit.
    pub estimated_memory_bytes: usize,
}

impl Default for TaskSpec {
    fn default() -> Self {
        Self {
            priority: TaskPriority::Normal,
            timeout: Duration::from_secs(30),
            estimated_memory_bytes: 0,
        }
    }
}

#[derive(Clone)]
pub struct TaskContext {
    cancel: watch::Receiver<bool>,
    shutdown: watch::Receiver<bool>,
}

impl TaskContext {
    pub fn is_cancelled(&self) -> bool {
        *self.cancel.borrow() || *self.shutdown.borrow()
    }

    pub async fn cancelled(&mut self) {
        if self.is_cancelled() {
            return;
        }
        tokio::select! {
            _ = self.cancel.changed() => {},
            _ = self.shutdown.changed() => {},
        }
    }
}

pub struct TaskHandle {
    pub id: u64,
    cancel: watch::Sender<bool>,
    result: oneshot::Receiver<Result<(), CoreError>>,
}

impl TaskHandle {
    pub fn cancel(&self) {
        let _ = self.cancel.send(true);
    }

    pub async fn wait(self) -> Result<(), CoreError> {
        self.result.await.unwrap_or(Err(CoreError::Interrupted))
    }
}

struct TaskRequest {
    id: u64,
    deadline: Instant,
    cancel: watch::Receiver<bool>,
    _cancel_sender: watch::Sender<bool>,
    completion: oneshot::Sender<Result<(), CoreError>>,
    job: TaskJob,
    reservation: TaskReservation,
}

struct TaskCompletionGuard {
    id: u64,
    completion: Option<oneshot::Sender<Result<(), CoreError>>>,
    _cancel_sender: watch::Sender<bool>,
    state: Arc<StateManager>,
    errors: Arc<ErrorHandler>,
    events: Arc<EventBus>,
    _reservation: Option<TaskReservation>,
}

impl TaskCompletionGuard {
    fn finish(&mut self, result: Result<(), CoreError>) {
        if let Some(completion) = self.completion.take() {
            self.state.running_finished();
            let code = match &result {
                Ok(()) => "ok",
                Err(error) => {
                    if !matches!(error, CoreError::TaskCancelled | CoreError::Interrupted) {
                        self.errors.record(error);
                    }
                    error.code()
                }
            };
            self.events.publish(
                "scheduler",
                CoreEvent::TaskFinished {
                    task_id: self.id,
                    result_code: code,
                },
            );
            // A completed handle must observe its budget returned immediately.
            drop(self._reservation.take());
            let _ = completion.send(result);
        }
    }
}

impl Drop for TaskCompletionGuard {
    fn drop(&mut self) {
        if self.completion.is_some() {
            self.finish(Err(CoreError::Interrupted));
        }
    }
}

struct AbortOnDrop<T>(JoinHandle<T>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub struct TaskScheduler {
    senders: [mpsc::Sender<TaskRequest>; 3],
    shutdown: watch::Sender<bool>,
    actor: Mutex<Option<JoinHandle<Result<(), CoreError>>>>,
    accepting: AtomicBool,
    next_id: AtomicU64,
    resources: Arc<ResourceManager>,
    state: Arc<StateManager>,
    errors: Arc<ErrorHandler>,
    shutdown_timeout: Duration,
}

impl TaskScheduler {
    pub fn new(
        queue_capacity: usize,
        max_concurrent: usize,
        shutdown_timeout: Duration,
        resources: Arc<ResourceManager>,
        state: Arc<StateManager>,
        errors: Arc<ErrorHandler>,
        events: Arc<EventBus>,
    ) -> Result<Self, CoreError> {
        if queue_capacity == 0 || max_concurrent == 0 || shutdown_timeout.is_zero() {
            return Err(CoreError::InvalidConfig("invalid scheduler bounds"));
        }
        let (high_tx, high_rx) = mpsc::channel(queue_capacity);
        let (normal_tx, normal_rx) = mpsc::channel(queue_capacity);
        let (low_tx, low_rx) = mpsc::channel(queue_capacity);
        let (shutdown, shutdown_rx) = watch::channel(false);
        let actor = tokio::spawn(run_dispatcher(
            [high_rx, normal_rx, low_rx],
            shutdown_rx,
            max_concurrent,
            shutdown_timeout,
            Arc::clone(&state),
            Arc::clone(&errors),
            events,
        ));
        Ok(Self {
            senders: [high_tx, normal_tx, low_tx],
            shutdown,
            actor: Mutex::new(Some(actor)),
            accepting: AtomicBool::new(true),
            next_id: AtomicU64::new(1),
            resources,
            state,
            errors,
            shutdown_timeout,
        })
    }

    pub fn submit<F, Fut>(&self, spec: TaskSpec, job: F) -> Result<TaskHandle, CoreError>
    where
        F: FnOnce(TaskContext) -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), CoreError>> + Send + 'static,
    {
        if !self.accepting.load(Ordering::Acquire) {
            return Err(CoreError::ShuttingDown);
        }
        if spec.timeout.is_zero() || spec.timeout > Duration::from_secs(3600) {
            return Err(CoreError::InvalidConfig(
                "task timeout must be >0 and <=1 hour",
            ));
        }
        let reservation = self.resources.reserve(spec.estimated_memory_bytes)?;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (cancel, cancel_rx) = watch::channel(false);
        let (completion, result) = oneshot::channel();
        let request = TaskRequest {
            id,
            deadline: Instant::now() + spec.timeout,
            cancel: cancel_rx,
            _cancel_sender: cancel.clone(),
            completion,
            job: Box::new(move |context| Box::pin(job(context))),
            reservation,
        };
        self.state.task_queued();
        match self.senders[spec.priority.index()].try_send(request) {
            Ok(()) => Ok(TaskHandle { id, cancel, result }),
            Err(error) => {
                self.state.task_rejected();
                let reason = match error {
                    mpsc::error::TrySendError::Full(_) => CoreError::QueueFull,
                    mpsc::error::TrySendError::Closed(_) => CoreError::ShuttingDown,
                };
                self.errors.record(&reason);
                Err(reason)
            }
        }
    }

    pub async fn shutdown(&self) -> Result<(), CoreError> {
        self.accepting.store(false, Ordering::Release);
        let _ = self.shutdown.send(true);
        if let Some(mut actor) = self.actor.lock().await.take() {
            match timeout(self.shutdown_timeout + Duration::from_secs(1), &mut actor).await {
                Ok(Ok(result)) => result,
                _ => {
                    actor.abort();
                    Err(CoreError::Interrupted)
                }
            }
        } else {
            Ok(())
        }
    }
}

async fn run_dispatcher(
    mut queues: [mpsc::Receiver<TaskRequest>; 3],
    mut shutdown: watch::Receiver<bool>,
    max_concurrent: usize,
    shutdown_timeout: Duration,
    state: Arc<StateManager>,
    errors: Arc<ErrorHandler>,
    events: Arc<EventBus>,
) -> Result<(), CoreError> {
    let mut running = JoinSet::new();
    let mut active = 0usize;
    let mut high_burst = 0;
    let mut lower_cursor = 0;
    loop {
        if *shutdown.borrow() {
            break;
        }
        if active < max_concurrent {
            if let Some(request) = next_ready(&mut queues, &mut high_burst, &mut lower_cursor) {
                if dispatch(request, &mut running, &shutdown, &state, &errors, &events) {
                    active += 1;
                }
                continue;
            }
        }
        let (high, rest) = queues.split_at_mut(1);
        let (normal, low) = rest.split_at_mut(1);
        tokio::select! {
            biased;
            _ = shutdown.changed() => {},
            result = running.join_next(), if active > 0 => {
                if let Some(result) = result {
                    active -= 1;
                    if result.is_err() {
                        errors.record(&CoreError::Interrupted);
                    }
                }
            },
            Some(request) = high[0].recv(), if active < max_concurrent => {
                if dispatch(request, &mut running, &shutdown, &state, &errors, &events) { active += 1; }
            },
            Some(request) = normal[0].recv(), if active < max_concurrent => {
                if dispatch(request, &mut running, &shutdown, &state, &errors, &events) { active += 1; }
            },
            Some(request) = low[0].recv(), if active < max_concurrent => {
                if dispatch(request, &mut running, &shutdown, &state, &errors, &events) { active += 1; }
            },
        }
    }
    for queue in &mut queues {
        queue.close();
        while let Ok(request) = queue.try_recv() {
            finish_queued(request, CoreError::Interrupted, &state, &events);
        }
    }
    if timeout(shutdown_timeout, async {
        while running.join_next().await.is_some() {}
    })
    .await
    .is_err()
    {
        running.abort_all();
        while running.join_next().await.is_some() {}
        errors.record(&CoreError::Interrupted);
        return Err(CoreError::Interrupted);
    }
    Ok(())
}

fn next_ready(
    queues: &mut [mpsc::Receiver<TaskRequest>; 3],
    high_burst: &mut usize,
    lower_cursor: &mut usize,
) -> Option<TaskRequest> {
    if *high_burst < 4 {
        if let Ok(request) = queues[0].try_recv() {
            *high_burst += 1;
            return Some(request);
        }
    }
    const LOWER_ORDER: [usize; 3] = [1, 1, 2];
    for offset in 0..LOWER_ORDER.len() {
        let position = (*lower_cursor + offset) % LOWER_ORDER.len();
        if let Ok(request) = queues[LOWER_ORDER[position]].try_recv() {
            *lower_cursor = (position + 1) % LOWER_ORDER.len();
            *high_burst = 0;
            return Some(request);
        }
    }
    if let Ok(request) = queues[0].try_recv() {
        *high_burst = 1;
        return Some(request);
    }
    None
}

fn finish_queued(request: TaskRequest, reason: CoreError, state: &StateManager, events: &EventBus) {
    state.queued_finished();
    events.publish(
        "scheduler",
        CoreEvent::TaskFinished {
            task_id: request.id,
            result_code: reason.code(),
        },
    );
    let _ = request.completion.send(Err(reason));
}

fn dispatch(
    request: TaskRequest,
    running: &mut JoinSet<()>,
    shutdown: &watch::Receiver<bool>,
    state: &Arc<StateManager>,
    errors: &Arc<ErrorHandler>,
    events: &Arc<EventBus>,
) -> bool {
    if *request.cancel.borrow() {
        finish_queued(request, CoreError::TaskCancelled, state, events);
        return false;
    }
    if request.deadline <= Instant::now() {
        finish_queued(request, CoreError::TaskTimeout, state, events);
        return false;
    }
    state.task_started();
    let mut guard = TaskCompletionGuard {
        id: request.id,
        completion: Some(request.completion),
        _cancel_sender: request._cancel_sender,
        state: Arc::clone(state),
        errors: Arc::clone(errors),
        events: Arc::clone(events),
        _reservation: Some(request.reservation),
    };
    let shutdown = shutdown.clone();
    running.spawn(async move {
        let result = execute_job(request.job, request.cancel, shutdown, request.deadline).await;
        guard.finish(result);
    });
    true
}

async fn execute_job(
    job: TaskJob,
    mut cancel: watch::Receiver<bool>,
    shutdown: watch::Receiver<bool>,
    deadline: Instant,
) -> Result<(), CoreError> {
    let context = TaskContext {
        cancel: cancel.clone(),
        shutdown: shutdown.clone(),
    };
    let mut inner = AbortOnDrop(tokio::spawn(async move { job(context).await }));
    tokio::select! {
        result = &mut inner.0 => match result {
            Ok(value) => value,
            Err(error) if error.is_panic() => Err(CoreError::TaskPanic),
            Err(_) => Err(CoreError::Interrupted),
        },
        _ = cancel.changed() => {
            let _ = timeout(Duration::from_millis(250), &mut inner.0).await;
            Err(CoreError::TaskCancelled)
        },
        // Shutdown is cooperative: the job sees the signal through TaskContext.
        // The dispatcher enforces the global drain deadline and aborts stragglers.
        _ = sleep_until(deadline) => Err(CoreError::TaskTimeout),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::sync::{Notify, Semaphore};

    use super::*;

    fn fixture(
        capacity: usize,
        concurrency: usize,
    ) -> (TaskScheduler, Arc<StateManager>, Arc<ResourceManager>) {
        let state = Arc::new(StateManager::default());
        let resources = ResourceManager::new(1024).unwrap();
        let scheduler = TaskScheduler::new(
            capacity,
            concurrency,
            Duration::from_secs(2),
            Arc::clone(&resources),
            Arc::clone(&state),
            Arc::new(ErrorHandler::new(16).unwrap()),
            Arc::new(EventBus::new(16, 2).unwrap()),
        )
        .unwrap();
        (scheduler, state, resources)
    }

    #[tokio::test]
    async fn runs_two_tasks_in_parallel_without_exceeding_limit() {
        let (scheduler, state, _) = fixture(3, 2);
        let started = Arc::new(AtomicUsize::new(0));
        let release = Arc::new(Semaphore::new(0));
        let mut handles = Vec::new();
        for _ in 0..3 {
            let started = Arc::clone(&started);
            let release = Arc::clone(&release);
            handles.push(
                scheduler
                    .submit(TaskSpec::default(), move |_| async move {
                        started.fetch_add(1, Ordering::SeqCst);
                        release.acquire().await.unwrap().forget();
                        Ok(())
                    })
                    .unwrap(),
            );
        }
        timeout(Duration::from_secs(1), async {
            while started.load(Ordering::SeqCst) < 2 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(started.load(Ordering::SeqCst), 2);
        assert_eq!(state.snapshot().tasks_running, 2);
        release.add_permits(3);
        for handle in handles {
            handle.wait().await.unwrap();
        }
        scheduler.shutdown().await.unwrap();
        assert_eq!(state.snapshot().tasks_running, 0);
    }

    #[tokio::test]
    async fn full_queue_rejects_without_leaking_reservation() {
        let (scheduler, _state, resources) = fixture(1, 1);
        let started = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let started_job = Arc::clone(&started);
        let release_job = Arc::clone(&release);
        let first = scheduler
            .submit(
                TaskSpec {
                    estimated_memory_bytes: 4,
                    ..TaskSpec::default()
                },
                move |_| async move {
                    started_job.notify_one();
                    release_job.notified().await;
                    Ok(())
                },
            )
            .unwrap();
        started.notified().await;
        let second = scheduler
            .submit(
                TaskSpec {
                    estimated_memory_bytes: 4,
                    ..TaskSpec::default()
                },
                |_| async { Ok(()) },
            )
            .unwrap();
        assert!(matches!(
            scheduler.submit(
                TaskSpec {
                    estimated_memory_bytes: 4,
                    ..TaskSpec::default()
                },
                |_| async { Ok(()) }
            ),
            Err(CoreError::QueueFull)
        ));
        assert_eq!(resources.snapshot().reserved_task_bytes, 8);
        release.notify_one();
        first.wait().await.unwrap();
        second.wait().await.unwrap();
        assert_eq!(resources.snapshot().reserved_task_bytes, 0);
        scheduler.shutdown().await.unwrap();
        assert_eq!(resources.snapshot().reserved_task_bytes, 0);
    }

    #[tokio::test]
    async fn cancellation_timeout_and_panic_are_isolated() {
        let (scheduler, _, _) = fixture(4, 2);
        let cancelled = scheduler
            .submit(TaskSpec::default(), |mut context| async move {
                context.cancelled().await;
                Ok(())
            })
            .unwrap();
        cancelled.cancel();
        assert_eq!(cancelled.wait().await, Err(CoreError::TaskCancelled));
        let timed_out = scheduler
            .submit(
                TaskSpec {
                    timeout: Duration::from_millis(20),
                    ..TaskSpec::default()
                },
                |_| async {
                    std::future::pending::<()>().await;
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(timed_out.wait().await, Err(CoreError::TaskTimeout));
        let panicked = scheduler
            .submit(TaskSpec::default(), |_| async {
                panic!("isolated test panic");
                #[allow(unreachable_code)]
                Ok(())
            })
            .unwrap();
        assert_eq!(panicked.wait().await, Err(CoreError::TaskPanic));
        scheduler
            .submit(TaskSpec::default(), |_| async { Ok(()) })
            .unwrap()
            .wait()
            .await
            .unwrap();
        scheduler.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn shutdown_drains_cooperative_work_and_rejects_new_work() {
        let (scheduler, state, _) = fixture(2, 1);
        let running = scheduler
            .submit(TaskSpec::default(), |mut context| async move {
                context.cancelled().await;
                Ok(())
            })
            .unwrap();
        timeout(Duration::from_secs(1), async {
            while state.snapshot().tasks_running == 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        scheduler.shutdown().await.unwrap();
        assert_eq!(running.wait().await, Ok(()));
        assert!(matches!(
            scheduler.submit(TaskSpec::default(), |_| async { Ok(()) }),
            Err(CoreError::ShuttingDown)
        ));
        assert_eq!(state.snapshot().tasks_running, 0);
    }

    #[tokio::test]
    async fn shutdown_aborts_uncooperative_work_at_deadline() {
        let state = Arc::new(StateManager::default());
        let resources = ResourceManager::new(1024).unwrap();
        let scheduler = TaskScheduler::new(
            1,
            1,
            Duration::from_millis(30),
            Arc::clone(&resources),
            Arc::clone(&state),
            Arc::new(ErrorHandler::new(16).unwrap()),
            Arc::new(EventBus::new(16, 2).unwrap()),
        )
        .unwrap();
        let started = Arc::new(Notify::new());
        let signal = Arc::clone(&started);
        let handle = scheduler
            .submit(
                TaskSpec {
                    estimated_memory_bytes: 16,
                    ..TaskSpec::default()
                },
                move |_| async move {
                    signal.notify_one();
                    std::future::pending::<()>().await;
                    Ok(())
                },
            )
            .unwrap();
        started.notified().await;
        assert_eq!(scheduler.shutdown().await, Err(CoreError::Interrupted));
        assert_eq!(handle.wait().await, Err(CoreError::Interrupted));
        assert_eq!(resources.snapshot().reserved_task_bytes, 0);
        assert_eq!(state.snapshot().tasks_running, 0);
    }

    #[tokio::test]
    async fn queued_interactive_work_precedes_background_work() {
        let (scheduler, _, _) = fixture(3, 1);
        let started = Arc::new(Notify::new());
        let release = Arc::new(Semaphore::new(0));
        let started_job = Arc::clone(&started);
        let release_job = Arc::clone(&release);
        let first = scheduler
            .submit(TaskSpec::default(), move |_| async move {
                started_job.notify_one();
                release_job.acquire().await.unwrap().forget();
                Ok(())
            })
            .unwrap();
        started.notified().await;
        let order = Arc::new(std::sync::Mutex::new(Vec::new()));
        let background_order = Arc::clone(&order);
        let background = scheduler
            .submit(
                TaskSpec {
                    priority: TaskPriority::Background,
                    ..TaskSpec::default()
                },
                move |_| async move {
                    background_order.lock().unwrap().push("background");
                    Ok(())
                },
            )
            .unwrap();
        let interactive_order = Arc::clone(&order);
        let interactive = scheduler
            .submit(
                TaskSpec {
                    priority: TaskPriority::Interactive,
                    ..TaskSpec::default()
                },
                move |_| async move {
                    interactive_order.lock().unwrap().push("interactive");
                    Ok(())
                },
            )
            .unwrap();
        release.add_permits(1);
        first.wait().await.unwrap();
        interactive.wait().await.unwrap();
        background.wait().await.unwrap();
        assert_eq!(*order.lock().unwrap(), vec!["interactive", "background"]);
        scheduler.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn dropping_handle_does_not_cancel_work() {
        let (scheduler, state, _) = fixture(1, 1);
        let completed = Arc::new(Notify::new());
        let completed_job = Arc::clone(&completed);
        let handle = scheduler
            .submit(TaskSpec::default(), move |_| async move {
                completed_job.notify_one();
                Ok(())
            })
            .unwrap();
        drop(handle);
        timeout(Duration::from_secs(1), completed.notified())
            .await
            .unwrap();
        scheduler.shutdown().await.unwrap();
        assert_eq!(state.snapshot().tasks_completed, 1);
    }
}
