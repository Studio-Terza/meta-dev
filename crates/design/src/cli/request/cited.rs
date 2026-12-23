use std::collections::BTreeSet;

use design_messages::{DetailId, Said};
use file_ports::Text;
use grammar::Grammar;
use grammar::detail::{Cited, Delivery};
use grammar::stamp::Short;
use json_derive::Ours;
use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Display, Newtype, Serialize};
use number_ports::Ordinal;

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Detail {
    project: Project,
    detail: DetailId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Delivered {
    pub detail: Detail,
    pub delivery: Delivery,
}

#[derive(Newtype, CheckedDeserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub(crate) struct Project(Text);

#[derive(Debug, thiserror::Error)]
#[error("a project is named in lowercase letters, digits and hyphens")]
pub(crate) struct Unprojected;

#[derive(Newtype, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub(crate) struct MessageRef(Text);

#[derive(Debug, thiserror::Error)]
#[error("a message id is its first eight hexadecimal digits, or the whole id")]
pub(crate) struct Unreferenced;

impl Detail {
    pub fn new(project: Project, detail: DetailId) -> Detail {
        Detail { project, detail }
    }

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Project, DetailId) -> Held) -> Held {
        built(&self.project, self.detail)
    }

    pub fn cited(&self, delivery: Delivery) -> Option<Cited> {
        self.detail.counted(|detail| Cited::new(&self.project.0, detail, delivery))
    }
}

impl From<&Cited> for Detail {
    fn from(cited: &Cited) -> Detail {
        cited.made(|project, detail, _delivery| Detail {
            project: Project(project.clone()),
            detail: DetailId::new(detail),
        })
    }
}

impl From<&Cited> for Delivered {
    fn from(cited: &Cited) -> Delivered {
        Delivered { detail: Detail::from(cited), delivery: cited.made(|_project, _detail, delivery| delivery) }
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
    pub fn found<'said>(&self, owners: &'said [Said]) -> Option<&'said Said> {
        let names = |whole: &Text| -> BTreeSet<Text> {
            Short::read(whole).map(|short| short.head).into_iter().chain([whole.clone()]).collect()
        };
        owners.iter().find(|said| said.made(|uuid, _at, _body| uuid.said(names).contains(&self.0)))
    }
}

impl Checked for MessageRef {
    type Error = Unreferenced;

    fn checked(text: Self::Inner) -> Result<MessageRef, Unreferenced> {
        Short::read(&text).map(|_short| MessageRef(text)).ok_or(Unreferenced)
    }
}

impl Checked for Project {
    type Error = Unprojected;

    fn checked(text: Self::Inner) -> Result<Project, Unprojected> {
        Cited::new(&text, Ordinal::default(), Delivery::Complete).map(|_cited| Project(text)).ok_or(Unprojected)
    }
}
