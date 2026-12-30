use crate::provenance::{Ours, Provenance};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub trait Decode: DeserializeOwned {}

pub trait Format {
    type Failure;

    fn decoded<Read: Decode>(text: &str) -> Result<Read, Self::Failure>;
}

pub trait Encode: Serialize + Provenance<Origin = Ours> {}

impl<Read: DeserializeOwned> Decode for Read {}

impl<Written: Serialize + Provenance<Origin = Ours> + ?Sized> Encode for Written {}
