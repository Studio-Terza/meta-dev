#[derive(json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Ended,
    Open,
}
