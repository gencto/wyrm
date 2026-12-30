use crate::{devices, refusals, ClientAddr, Gateway};
use std::sync::Arc;

wyrm_core::name_enum! {
    /// What a request the gateway refused (`AuditEvent::Denied`) was: a WebSocket op
    /// (`ws::op::OpName`, the same names), the approval of an agent's plan, or a
    /// config-level change without its step-up. Its name is the audit record's `op`.
    pub enum DeniedFor as "refused gateway request" without codec {
        Meta => "meta",
        Children => "children",
        List => "list",
        Subscribe => "subscribe",
        Unsubscribe => "unsubscribe",
        Set => "set",
        Invoke => "invoke",
        Check => "check",
        History => "history",
        Doc => "doc",
        Me => "me",
        Approve => "approve",
        ConfirmRequired => "confirm_required",
    }
}

/// Security events for the audit trail. Never carries passwords or tokens.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum AuditEvent {
    LoginOk {
        user: String,
        ip: ClientAddr,
    },
    /// `reason`: `bad_credentials`, `disabled`, `rate_limited` or `setup_code_wrong` (a
    /// wrong code on `/api/setup`, ADR 0051 §3).
    LoginFailed {
        user: String,
        ip: ClientAddr,
        reason: &'static str,
    },
    /// `change`: `add`, `password`, `roles`, `disabled`, `enabled`, `remove`. `by` is
    /// `user:<name>`, or `setup` for the first admin of a setup code (ADR 0051 §3).
    UserChanged {
        by: String,
        user: String,
        change: &'static str,
    },
    /// Refused by the gateway's own grant check (before Zenoh). `repeats` is 0 for a
    /// refusal as it happened; above 0, the record counts the same refusals (user, op,
    /// key) after the first one of a window ([`refusals`], ADR 0062). `key` is
    /// [`refusals::OTHER_KEYS`] for the keys past a user's bound.
    Denied {
        user: String,
        op: DeniedFor,
        key: String,
        repeats: u64,
    },
    /// The user signed an MCP client in (ADR 0041): its name as it registered
    /// and what the person allowed.
    McpGranted {
        user: String,
        client: String,
        write: bool,
        config: bool,
    },
    /// The gateway signed approvals of an agent's plan for the user (ADR 0049): the task
    /// and the request keys of the steps, `skipped` those left out.
    Approved {
        user: String,
        task: String,
        steps: Vec<String>,
        skipped: usize,
    },
    /// A device key was registered (ADR 0050): its id, name and platform, never the key.
    DeviceAdded {
        user: String,
        device: String,
        name: String,
        platform: devices::Platform,
        ip: ClientAddr,
    },
    DeviceLogin {
        user: String,
        device: String,
        ip: ClientAddr,
    },
    /// A device request refused: `code` is the refusal code, or for a bare refusal what was
    /// wrong (`unknown_device`, `bad_signature`, `bad_nonce`, `bad_registration`,
    /// `rate_limited`; `origin_not_allowed` is both). `user` when the device is known.
    DeviceRefused {
        user: Option<String>,
        device: String,
        ip: ClientAddr,
        code: &'static str,
    },
    /// A session confirmed with `method` `device` or `password`; `request` the hex hash the
    /// device signed (empty for the password).
    StepUp {
        user: String,
        method: &'static str,
        request: String,
    },
    DeviceRemoved {
        user: String,
        device: String,
        by: String,
    },
    /// The sign-in methods or the local mode changed (ADR 0060): `change` is `add`,
    /// `edit`, `remove`, `secret`, `local`, `test`; `method` the method's id (the mode's
    /// name for `local`). Never a secret.
    SignInChanged {
        by: String,
        method: String,
        change: &'static str,
    },
    /// A method's attribute mapping changed (ADR 0061): the names it maps now, never a
    /// value (empty: it maps nothing any more).
    SignInAttributes {
        by: String,
        method: String,
        names: Vec<String>,
    },
    /// A person without a role asked for access.
    AccessRequested {
        user: String,
    },
    /// An admin gave a role by hand (answering a request or on the user's page).
    AccessGiven {
        user: String,
        role: String,
        until: Option<u64>,
        by: String,
    },
    AccessDeclined {
        user: String,
        by: String,
    },
    /// A company user's sessions ended: `why` is `recheck_refused` (the IdP refused the
    /// refresh), `not_in_directory`, `disabled_in_directory`, `no_role_left`,
    /// `hand_role_ended`, `admin` (signed out by an admin) or `method_off` (its sign-in
    /// method was turned off).
    SessionsEnded {
        user: String,
        why: &'static str,
    },
    /// A viewer server's record (ADR 0078) changed. `by`: `user:<admin>`, or `viewer:<id>`
    /// for a renewal; `change`: `add`, `enabled`, `disabled`, `remove`, `certificate`.
    ViewerChanged {
        by: String,
        viewer: String,
        change: &'static str,
    },
    /// A session for one project (ADR 0078) was `created` or `ended` by its tab.
    ViewerSession {
        user: String,
        project: String,
        keys: usize,
        write: bool,
        change: &'static str,
        ip: ClientAddr,
    },
}

pub(crate) type AuditHook = Arc<dyn Fn(AuditEvent) + Send + Sync>;

impl Gateway {
    pub fn set_audit(&self, hook: impl Fn(AuditEvent) + Send + Sync + 'static) {
        *self.audit.write().unwrap_or_else(|p| p.into_inner()) = Some(Arc::new(hook));
    }

    pub(crate) fn audit(&self, ev: AuditEvent) {
        // the sessions of a person ended: their attributes go at once (ADR 0061 §2.4)
        if let AuditEvent::SessionsEnded { user, .. } = &ev {
            self.drop_attrs(user);
        }
        let ev = match ev {
            AuditEvent::Denied {
                user,
                op,
                key,
                repeats: 0,
            } => {
                let same = refusals::Same { user, op, key };
                let noted = self.refusals_lock().note(same, std::time::Instant::now());
                if let Some(c) = noted.ended {
                    self.write_audit(counted(c));
                }
                let Some(same) = noted.write else {
                    return;
                };
                AuditEvent::Denied {
                    user: same.user,
                    op: same.op,
                    key: same.key,
                    repeats: 0,
                }
            }
            ev => ev,
        };
        self.write_audit(ev);
    }

    fn write_audit(&self, ev: AuditEvent) {
        let hook = self.audit.read().unwrap_or_else(|p| p.into_inner()).clone();
        if let Some(h) = hook {
            h(ev);
        }
    }

    fn refusals_lock(&self) -> std::sync::MutexGuard<'_, refusals::Refusals> {
        self.refusals.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Write the counts of the refusal windows that have ended ([`refusals`]); the
    /// server calls it every [`refusals::SWEEP`].
    pub fn flush_due_refusals(&self) {
        let due = self.refusals_lock().due(std::time::Instant::now());
        for c in due {
            self.write_audit(counted(c));
        }
    }

    /// Close every refusal window now and write its count: the server calls it when it
    /// stops, so no refusal is left uncounted. Calling it again writes nothing more.
    pub fn flush_refusals(&self) {
        let all = self.refusals_lock().drain();
        for c in all {
            self.write_audit(counted(c));
        }
    }
}

/// The record of a refusal window that ended with repeats.
fn counted(c: refusals::Counted) -> AuditEvent {
    AuditEvent::Denied {
        user: c.same.user,
        op: c.same.op,
        key: c.same.key,
        repeats: c.repeats,
    }
}
