use newtype_derive::{Display, Newtype};
use number_ports::Count;

#[derive(Newtype, Display, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Missed(Count);

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub enum Axis {
    Trigger,
    Activity,
}
