use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use store_derive::{Column, Spelled};

#[derive(serde::Deserialize, Spelled, strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
#[strum(serialize_all = "lowercase")]
pub enum PullState {
    Merged,
    Open,
    Closed,
}

#[derive(
    serde::Deserialize,
    serde::Serialize,
    json_derive::Ours,
    strum::VariantArray,
    strum::Display,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Workflow {
    Ci,
    Mutants,
    #[serde(other)]
    Other,
}

#[derive(Newtype, Column, Display, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeadName(String);
