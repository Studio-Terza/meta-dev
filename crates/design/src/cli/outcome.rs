use crate::HookEvent;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ingested,
    Ledgered,
    Settings,
    Hooked(HookEvent),
    Blocked,
    Found,
    Escalated,
    Released,
    Respelled,
    Waited,
    Spawned,
    Reconciled,
    Versioned,
    Recalled,
    Planted,
    Remembered,
}
