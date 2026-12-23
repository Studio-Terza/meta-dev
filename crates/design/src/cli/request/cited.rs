use design_messages::{DetailId, Said};
use file_ports::Text;
use grammar::detail::{Cited, Delivery};
use json_derive::Ours;
use newtype::{Checked, Passed};
use newtype_derive::{CheckedDeserialize, Display, Newtype, Serialize};
use number_ports::Ordinal;
use transcript_ports::Uuid;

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
#[error("a message id is eight or more hexadecimal digits")]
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
    const SHORTEST: usize = 8;

    pub fn found<'said>(&self, owners: &'said [Said]) -> Option<&'said Said> {
        let short: &str = self.0.as_ref();
        let prefixed = |uuid: &Uuid| uuid.said(|whole| whole.as_ref().get(..short.len()) == Some(short));
        owners.iter().find(|said| said.made(|uuid, _at, _body| prefixed(uuid)))
    }
}

impl Checked for MessageRef {
    type Error = Unreferenced;

    fn checked(text: &Self::Inner) -> Result<Passed, Unreferenced> {
        let spelled: &str = text.as_ref();
        let hexadecimal = spelled.chars().all(|letter| letter.is_ascii_hexdigit());
        (hexadecimal && spelled.len() >= MessageRef::SHORTEST).then_some(Passed).ok_or(Unreferenced)
    }
}

impl Checked for Project {
    type Error = Unprojected;

    fn checked(text: &Self::Inner) -> Result<Passed, Unprojected> {
        Cited::new(text, Ordinal::default(), Delivery::Complete).map(|_cited| Passed).ok_or(Unprojected)
    }
}
