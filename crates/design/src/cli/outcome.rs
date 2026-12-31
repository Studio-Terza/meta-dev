use crate::HookEvent;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Settings,
    Hooked(HookEvent),
    Blocked,
    Spawned,
    Cleared,
    Recalled,
}
