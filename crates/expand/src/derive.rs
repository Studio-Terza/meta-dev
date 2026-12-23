use file_ports::{Files, Location};

use crate::configured::Configured;
use crate::expansion::{Embedding, Expansion};
use crate::machine::{Edge, Keyed, Next, Patch, Step};
use crate::measured::Measured;
use crate::newtype::{
    CheckedDeserializing, Constructors, Deserializing, Formatting, Generating, Parsed, Serializing, Spelled,
};
use crate::port::{Ask, Built, Protocol, Real, Request};
use crate::provenance::{Foreign, Ours};
use crate::store::{Columns, Schema, Statement};
use crate::tree::Embedded;
use crate::written::Written;

#[derive(strum::Display, Clone, Copy, Debug)]
#[strum(serialize_all = "kebab-case")]
pub enum Derive {
    Ask,
    Built,
    CheckedDeserializing,
    Columns,
    Constructors,
    Deserializing,
    Edge,
    Foreign,
    Formatting,
    Generating,
    Keyed,
    Measured,
    Next,
    Ours,
    Parsed,
    Patch,
    Protocol,
    Real,
    Request,
    Serializing,
    Spelled,
    Step,
}

#[derive(Clone, Copy, Debug)]
pub enum Embed {
    Configured,
    Schema,
    Statement,
    Tree,
}

impl Derive {
    #[must_use]
    pub fn derived(self, written: &Written) -> Written {
        let expansion = match self {
            Derive::Ask => Ask::expansion,
            Derive::Built => Built::expansion,
            Derive::CheckedDeserializing => CheckedDeserializing::expansion,
            Derive::Columns => Columns::expansion,
            Derive::Constructors => Constructors::expansion,
            Derive::Deserializing => Deserializing::expansion,
            Derive::Edge => Edge::expansion,
            Derive::Foreign => Foreign::expansion,
            Derive::Formatting => Formatting::expansion,
            Derive::Generating => Generating::expansion,
            Derive::Keyed => Keyed::expansion,
            Derive::Measured => Measured::expansion,
            Derive::Next => Next::expansion,
            Derive::Ours => Ours::expansion,
            Derive::Parsed => Parsed::expansion,
            Derive::Patch => Patch::expansion,
            Derive::Protocol => Protocol::expansion,
            Derive::Real => Real::expansion,
            Derive::Request => Request::expansion,
            Derive::Serializing => Serializing::expansion,
            Derive::Spelled => Spelled::expansion,
            Derive::Step => Step::expansion,
        };
        Written::from(written.read().and_then(expansion))
    }
}

impl Embed {
    #[must_use]
    pub fn embedded(self, written: &Written, files: &impl Files, base: &Location) -> Written {
        Written::from(written.read().and_then(|item| match self {
            Embed::Configured => Configured::embedding(item, files, base),
            Embed::Schema => Schema::embedding(item, files, base),
            Embed::Statement => Statement::embedding(item, files, base),
            Embed::Tree => Embedded::embedding(item, files, base),
        }))
    }
}
