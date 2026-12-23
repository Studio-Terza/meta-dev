use std::num::NonZeroU32;

use design_messages::{DetailId, Said};
use grammar::detail::{Cited, Citing, Delivery};
use json_derive::Ours;
use newtype::{Checked, Passed};
use newtype_derive::{CheckedDeserialize, Deserialize, Display, Newtype, Serialize};
use transcript_ports::Uuid;

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Detail {
    project: Project,
    detail: DetailNumber,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Delivered {
    pub detail: Detail,
    pub delivery: Delivery,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DetailNumber(NonZeroU32);

#[derive(Newtype, CheckedDeserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub(crate) struct Project(String);

#[derive(Debug, thiserror::Error)]
#[error("a project is named in lowercase letters, digits and hyphens")]
pub(crate) struct Unprojected;

#[derive(Newtype, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub(crate) struct MessageRef(String);

#[derive(Debug, thiserror::Error)]
#[error("a message id is eight or more hexadecimal digits")]
pub(crate) struct Unreferenced;

impl Detail {
    pub fn new(project: Project, detail: DetailNumber) -> Detail {
        Detail { project, detail }
    }

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Project, DetailNumber) -> Held) -> Held {
        built(&self.project, self.detail)
    }

    pub fn cited(&self, delivery: Delivery) -> Option<Cited<'_>> {
        Cited::new(&self.project.0, self.detail.0, delivery)
    }
}

impl DetailNumber {
    #[must_use]
    pub fn id(self) -> DetailId {
        DetailId::new(i64::from(self.0.get()))
    }
}

impl Citing<'_> for Detail {
    fn cited(project: &str, detail: NonZeroU32, _delivery: Delivery) -> Detail {
        Detail { project: Project(project.to_owned()), detail: DetailNumber(detail) }
    }
}

impl Citing<'_> for Delivered {
    fn cited(project: &str, detail: NonZeroU32, delivery: Delivery) -> Delivered {
        Delivered { detail: <Detail as Citing<'_>>::cited(project, detail, delivery), delivery }
    }
}

impl Delivered {
    pub fn joined(held: Vec<Delivered>, cited: Delivered) -> Vec<Delivered> {
        if held.iter().any(|earlier| earlier.detail == cited.detail) {
            held.into_iter().map(|earlier| earlier.parted(&cited)).collect()
        } else {
            held.into_iter().chain([cited]).collect()
        }
    }

    fn parted(self, cited: &Delivered) -> Delivered {
        let delivery = match cited.delivery {
            Delivery::Partial if self.detail == cited.detail => Delivery::Partial,
            Delivery::Complete | Delivery::Partial => self.delivery,
        };
        Delivered { delivery, ..self }
    }
}

impl MessageRef {
    const SHORTEST: usize = 8;

    pub fn found<'said>(&self, owners: &'said [Said]) -> Option<&'said Said> {
        let prefixed = |uuid: &Uuid| uuid.said(|whole| whole.get(..self.0.len()) == Some(self.0.as_str()));
        owners.iter().find(|said| said.made(|uuid, _at, _body| prefixed(uuid)))
    }
}

impl Checked for MessageRef {
    type Error = Unreferenced;

    fn checked(text: &Self::Inner) -> Result<Passed, Unreferenced> {
        let hexadecimal = text.chars().all(|letter| letter.is_ascii_hexdigit());
        (hexadecimal && text.len() >= MessageRef::SHORTEST).then_some(Passed).ok_or(Unreferenced)
    }
}

impl Checked for Project {
    type Error = Unprojected;

    fn checked(text: &Self::Inner) -> Result<Passed, Unprojected> {
        Cited::new(text, NonZeroU32::MIN, Delivery::Complete).map(|_cited| Passed).ok_or(Unprojected)
    }
}
