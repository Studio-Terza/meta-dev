use crate::HookEvent;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ingested,
    Settings,
    Hooked(HookEvent),
    Blocked,
    Briefed,
    Escalated,
    Released,
    Respelled,
    Waited,
    Reconciled,
    Versioned,
}
