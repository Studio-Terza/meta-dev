use crate::{Ours, Provenance};

#[derive(serde::Deserialize, serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(from = "bool", into = "bool")]
pub enum Switch {
    On,
    #[default]
    Off,
}

impl Provenance for Switch {
    type Origin = Ours;
}

impl From<bool> for Switch {
    fn from(on: bool) -> Switch {
        if on { Switch::On } else { Switch::Off }
    }
}

impl From<Switch> for bool {
    fn from(switch: Switch) -> bool {
        switch == Switch::On
    }
}
