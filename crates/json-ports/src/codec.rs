use crate::provenance::{Ours, Provenance};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub trait Decode: DeserializeOwned + Provenance {}

pub trait Format {
    type Failure;

    fn read<Read: Decode>(text: &str) -> Result<Read, Self::Failure>;
}

pub trait Encode: Serialize + Provenance<Origin = Ours> {}

impl<Read: DeserializeOwned + Provenance> Decode for Read {}

impl<Written: Serialize + Provenance<Origin = Ours> + ?Sized> Encode for Written {}
