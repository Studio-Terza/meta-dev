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
    Installed,
    Labelled,
    Backtested,
}
