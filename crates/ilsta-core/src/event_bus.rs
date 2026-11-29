use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::sync::mpsc;

use crate::error::CoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreEvent {
    RuntimeStarted,
    RuntimeStopping,
    ModuleStarted {
        module: String,
    },
    ModuleUnavailable {
        module: String,
    },
    TaskFinished {
        task_id: u64,
        result_code: &'static str,
    },
    HealthChanged {
        module: String,
        healthy: bool,
    },
    ErrorRecorded {
        code: &'static str,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventEnvelope {
    pub event_id: u64,
    pub schema_version: u16,
    pub occurred_at_ms: u64,
    pub producer: &'static str,
    pub correlation_id: Option<u64>,
    pub causation_id: Option<u64>,
    pub payload: CoreEvent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublishResult {
    pub delivered: usize,
    pub dropped: usize,
}

pub struct EventBus {
    capacity: usize,
    subscriber_limit: usize,
    next_id: AtomicU64,
    dropped: AtomicU64,
    subscribers: Mutex<Vec<mpsc::Sender<EventEnvelope>>>,
}

impl EventBus {
    pub fn new(capacity: usize, subscriber_limit: usize) -> Result<Self, CoreError> {
        if capacity == 0 || subscriber_limit == 0 {
            return Err(CoreError::InvalidConfig("event bounds must be positive"));
        }
        Ok(Self {
            capacity,
            subscriber_limit,
            next_id: AtomicU64::new(1),
            dropped: AtomicU64::new(0),
            subscribers: Mutex::new(Vec::new()),
        })
    }

    pub fn subscribe(&self) -> Result<mpsc::Receiver<EventEnvelope>, CoreError> {
        let mut subscribers = self.subscribers.lock().unwrap_or_else(|e| e.into_inner());
        subscribers.retain(|sender| !sender.is_closed());
        if subscribers.len() >= self.subscriber_limit {
            return Err(CoreError::ResourceLimit);
        }
        let (sender, receiver) = mpsc::channel(self.capacity);
        subscribers.push(sender);
        Ok(receiver)
    }

    /// Non-blocking delivery for operational events only. Durable events require the later outbox.
    pub fn publish(&self, producer: &'static str, payload: CoreEvent) -> PublishResult {
        let event_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let occurred_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let envelope = EventEnvelope {
            event_id,
            schema_version: 1,
            occurred_at_ms,
            producer,
            correlation_id: None,
            causation_id: None,
            payload,
        };
        let mut subscribers = self.subscribers.lock().unwrap_or_else(|e| e.into_inner());
        let mut result = PublishResult {
            delivered: 0,
            dropped: 0,
        };
        subscribers.retain(|sender| match sender.try_send(envelope.clone()) {
            Ok(()) => {
                result.delivered += 1;
                true
            }
            Err(mpsc::error::TrySendError::Full(_)) => {
                result.dropped += 1;
                true
            }
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        });
        self.dropped
            .fetch_add(result.dropped as u64, Ordering::Relaxed);
        result
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::{CoreEvent, EventBus};

    #[tokio::test]
    async fn bounded_delivery_reports_loss_to_slow_subscriber() {
        let bus = EventBus::new(1, 1).unwrap();
        let mut subscriber = bus.subscribe().unwrap();
        assert_eq!(bus.publish("test", CoreEvent::RuntimeStarted).delivered, 1);
        assert_eq!(bus.publish("test", CoreEvent::RuntimeStopping).dropped, 1);
        assert_eq!(bus.dropped(), 1);
        assert_eq!(
            subscriber.recv().await.unwrap().payload,
            CoreEvent::RuntimeStarted
        );
    }

    #[test]
    fn closed_subscriber_is_removed_before_limit_check() {
        let bus = EventBus::new(1, 1).unwrap();
        drop(bus.subscribe().unwrap());
        assert!(bus.subscribe().is_ok());
    }
}
