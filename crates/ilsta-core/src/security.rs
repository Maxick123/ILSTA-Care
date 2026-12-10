//! Deny-by-default command policy. No privileged OS executor is exposed in Foundation.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static NEXT_ENGINE_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    ReadRuntime,
    ChangePreferences,
    ChangeScheduling,
    ModifySystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ReadStatus,
    ReadCapabilities,
    ReadPreferences,
    ReadCrashReports,
    ReadFeedback,
    ReadAudit,
    PreviewFeedback,
    WritePreferences,
    DeleteCrashReport,
    ExportCrashReport,
    SaveFeedback,
    DeleteFeedback,
    ExportFeedback,
    QueueFeedback,
    SetGamingPriority,
    SetRuntimeProfile,
    ModifySystem,
}

impl Action {
    pub const fn permission(self) -> Permission {
        match self {
            Self::ReadStatus
            | Self::ReadCapabilities
            | Self::ReadPreferences
            | Self::ReadCrashReports
            | Self::ReadFeedback
            | Self::ReadAudit
            | Self::PreviewFeedback => Permission::ReadRuntime,
            Self::WritePreferences
            | Self::DeleteCrashReport
            | Self::ExportCrashReport
            | Self::SaveFeedback
            | Self::DeleteFeedback
            | Self::ExportFeedback => Permission::ChangePreferences,
            Self::QueueFeedback => Permission::ChangePreferences,
            Self::SetGamingPriority | Self::SetRuntimeProfile => Permission::ChangeScheduling,
            Self::ModifySystem => Permission::ModifySystem,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::ReadStatus => "read_status",
            Self::ReadCapabilities => "read_capabilities",
            Self::ReadPreferences => "read_preferences",
            Self::ReadCrashReports => "read_crash_reports",
            Self::ReadFeedback => "read_feedback",
            Self::ReadAudit => "read_audit",
            Self::PreviewFeedback => "preview_feedback",
            Self::WritePreferences => "write_preferences",
            Self::DeleteCrashReport => "delete_crash_report",
            Self::ExportCrashReport => "export_crash_report",
            Self::SaveFeedback => "save_feedback",
            Self::DeleteFeedback => "delete_feedback",
            Self::ExportFeedback => "export_feedback",
            Self::QueueFeedback => "queue_feedback",
            Self::SetGamingPriority => "set_gaming_priority",
            Self::SetRuntimeProfile => "set_runtime_profile",
            Self::ModifySystem => "modify_system",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum PolicyError {
    Unauthorized,
    InvalidInput,
    ConfirmationRequired,
    ConfirmationExpired,
    UnsupportedPrivilege,
}

/// A one-time token scoped to a single allowlisted operation and caller.
pub struct Confirmation {
    id: u64,
    engine_id: u64,
    action: Action,
    caller: &'static str,
    expires_at: Instant,
}

#[derive(Debug, Clone)]
pub struct AuditEntry {
    pub sequence: u64,
    pub action: &'static str,
    pub outcome: &'static str,
}

/// Only fixed action names and outcomes are recorded: no paths, user text, or secrets.
pub struct PolicyEngine {
    engine_id: u64,
    next_id: AtomicU64,
    audit: Mutex<VecDeque<AuditEntry>>,
}

impl Default for PolicyEngine {
    fn default() -> Self {
        Self {
            engine_id: NEXT_ENGINE_ID.fetch_add(1, Ordering::Relaxed),
            next_id: AtomicU64::new(1),
            audit: Mutex::new(VecDeque::with_capacity(128)),
        }
    }
}

impl PolicyEngine {
    const AUDIT_LIMIT: usize = 128;
    const CONFIRMATION_TTL: Duration = Duration::from_secs(30);

    fn record(&self, action: Action, outcome: &'static str) {
        let sequence = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut entries = self
            .audit
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if entries.len() == Self::AUDIT_LIMIT {
            entries.pop_front();
        }
        entries.push_back(AuditEntry {
            sequence,
            action: action.name(),
            outcome,
        });
    }

    pub fn audit_snapshot(&self) -> Vec<AuditEntry> {
        self.audit
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    /// Caller identity is supplied by the host, never by untrusted IPC payload.
    pub fn authorize_read(&self, caller: &'static str, action: Action) -> Result<(), PolicyError> {
        if caller != "main" || action.permission() != Permission::ReadRuntime {
            self.record(action, "denied");
            return Err(PolicyError::Unauthorized);
        }
        self.record(action, "allowed");
        Ok(())
    }

    /// Only changes app-owned preferences or deletes a local crash report.
    /// No system configuration, scheduling, or privileged operation is granted.
    pub fn authorize_preference_write(
        &self,
        caller: &'static str,
        action: Action,
    ) -> Result<(), PolicyError> {
        if caller != "main"
            || !matches!(
                action,
                Action::WritePreferences
                    | Action::DeleteCrashReport
                    | Action::ExportCrashReport
                    | Action::SaveFeedback
                    | Action::DeleteFeedback
                    | Action::ExportFeedback
                    | Action::QueueFeedback
            )
        {
            self.record(action, "denied");
            return Err(PolicyError::Unauthorized);
        }
        self.record(action, "allowed");
        Ok(())
    }

    /// The host must display an operation description and request an explicit click first.
    /// Generating a confirmation never performs the operation.
    pub fn prepare(
        &self,
        caller: &'static str,
        action: Action,
        user_confirmed: bool,
    ) -> Result<Confirmation, PolicyError> {
        if caller != "main" {
            self.record(action, "denied");
            return Err(PolicyError::Unauthorized);
        }
        if action.permission() == Permission::ModifySystem {
            self.record(action, "unsupported_privilege");
            return Err(PolicyError::UnsupportedPrivilege);
        }
        if action.permission() != Permission::ChangeScheduling {
            self.record(action, "denied");
            return Err(PolicyError::Unauthorized);
        }
        if !user_confirmed {
            self.record(action, "confirmation_required");
            return Err(PolicyError::ConfirmationRequired);
        }
        self.record(action, "confirmed");
        Ok(Confirmation {
            id: self.next_id.fetch_add(1, Ordering::Relaxed),
            engine_id: self.engine_id,
            action,
            caller,
            expires_at: Instant::now() + Self::CONFIRMATION_TTL,
        })
    }

    pub fn consume(&self, confirmation: Confirmation, action: Action) -> Result<(), PolicyError> {
        if confirmation.id == 0
            || confirmation.engine_id != self.engine_id
            || confirmation.caller != "main"
            || confirmation.action != action
        {
            self.record(action, "denied");
            return Err(PolicyError::Unauthorized);
        }
        if Instant::now() >= confirmation.expires_at {
            self.record(action, "expired");
            return Err(PolicyError::ConfirmationExpired);
        }
        self.record(action, "allowed");
        Ok(())
    }
}

/// Bounded, deliberately strict validator for any future user supplied operation label.
pub fn validate_label(value: &str) -> Result<&str, PolicyError> {
    if value.is_empty()
        || value.len() > 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(PolicyError::InvalidInput);
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_write_never_grants_system_or_scheduling_rights() {
        let policy = PolicyEngine::default();
        assert!(policy
            .authorize_read("main", Action::ReadPreferences)
            .is_ok());
        assert!(policy
            .authorize_preference_write("main", Action::WritePreferences)
            .is_ok());
        assert_eq!(
            policy.authorize_preference_write("other", Action::WritePreferences),
            Err(PolicyError::Unauthorized)
        );
        assert_eq!(
            policy.authorize_preference_write("main", Action::ModifySystem),
            Err(PolicyError::Unauthorized)
        );
        assert_eq!(
            policy.authorize_preference_write("main", Action::SetGamingPriority),
            Err(PolicyError::Unauthorized)
        );
        assert_eq!(
            policy.authorize_read("main", Action::WritePreferences),
            Err(PolicyError::Unauthorized)
        );
    }

    #[test]
    fn privileged_actions_are_never_authorized() {
        let policy = PolicyEngine::default();
        assert_eq!(
            policy.prepare("main", Action::ModifySystem, true).err(),
            Some(PolicyError::UnsupportedPrivilege)
        );
        assert_eq!(
            policy.authorize_read("guest", Action::ReadStatus),
            Err(PolicyError::Unauthorized)
        );
    }

    #[test]
    fn confirmation_is_scoped_consumed_and_explicit() {
        let policy = PolicyEngine::default();
        let action = Action::SetGamingPriority;
        assert_eq!(
            policy.prepare("main", action, false).err(),
            Some(PolicyError::ConfirmationRequired)
        );
        let confirmation = policy.prepare("main", action, true).unwrap();
        assert_eq!(
            policy.consume(confirmation, Action::ReadStatus),
            Err(PolicyError::Unauthorized)
        );
        let confirmation = policy.prepare("main", action, true).unwrap();
        assert!(policy.consume(confirmation, action).is_ok());
        assert!(policy
            .audit_snapshot()
            .iter()
            .all(|entry| entry.action == "set_gaming_priority" || entry.action == "read_status"));
    }

    #[test]
    fn validation_rejects_injection_and_audit_is_bounded() {
        assert!(validate_label("cpu_task_1").is_ok());
        assert!(validate_label("cpu; rm /s").is_err());
        let policy = PolicyEngine::default();
        for _ in 0..140 {
            let _ = policy.authorize_read("main", Action::ReadStatus);
        }
        assert_eq!(policy.audit_snapshot().len(), 128);
    }

    #[test]
    fn feedback_deletion_is_allowed_only_for_the_main_caller() {
        let policy = PolicyEngine::default();
        assert_eq!(
            policy.authorize_preference_write("main", Action::DeleteFeedback),
            Ok(())
        );
        assert_eq!(
            policy.authorize_preference_write("guest", Action::DeleteFeedback),
            Err(PolicyError::Unauthorized)
        );
        assert_eq!(
            policy.authorize_read("main", Action::DeleteFeedback),
            Err(PolicyError::Unauthorized)
        );
        assert_eq!(
            policy.authorize_preference_write("main", Action::ModifySystem),
            Err(PolicyError::Unauthorized)
        );
    }

    #[test]
    fn expired_and_wrong_caller_confirmations_are_rejected() {
        let policy = PolicyEngine::default();
        assert_eq!(
            policy
                .prepare("guest", Action::SetGamingPriority, true)
                .err(),
            Some(PolicyError::Unauthorized)
        );
        let mut expired = policy
            .prepare("main", Action::SetGamingPriority, true)
            .unwrap();
        expired.expires_at = Instant::now() - Duration::from_millis(1);
        assert_eq!(
            policy.consume(expired, Action::SetGamingPriority),
            Err(PolicyError::ConfirmationExpired)
        );
        let foreign = PolicyEngine::default();
        let foreign_approval = foreign
            .prepare("main", Action::SetGamingPriority, true)
            .unwrap();
        assert_eq!(
            policy.consume(foreign_approval, Action::SetGamingPriority),
            Err(PolicyError::Unauthorized)
        );
    }
}
