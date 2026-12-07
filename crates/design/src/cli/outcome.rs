use crate::HookEvent;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ingested,
    Ledgered,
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
    Recalled,
    Planted,
    Remembered,
    Consolidated,
}
