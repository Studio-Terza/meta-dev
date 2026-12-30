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
    Respelled,
    Waited,
    Spawned,
    Reconciled,
    Versioned,
    Recalled,
    Planted,
    Remembered,
}
