use newtype_derive::Spelled;

#[derive(
    Spelled, strum::Display, strum::EnumString, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
#[strum(serialize_all = "snake_case")]
pub enum Authorship {
    Owner,
    Lead,
}
