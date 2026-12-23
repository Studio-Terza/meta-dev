use file_ports::{Location, Text};
use json_derive::Ours;

#[derive(serde::Serialize, serde::Deserialize, Ours, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub path: Location,
    pub text: Text,
}

#[derive(strum::Display, strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    #[strum(serialize = "golden-differs")]
    Differed,
}
