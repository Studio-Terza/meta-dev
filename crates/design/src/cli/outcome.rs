use crate::HookEvent;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ingested,
    Ledgered,
    Settings,
    Hooked(HookEvent),
    Blocked,
    Found,
    Waited,
    Spawned,
    Cleared,
    Recalled,
    Planted,
    Remembered,
}
