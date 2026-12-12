use std::num::NonZeroU32;

use gh_ports::{CommitMessage, PullBody};
use grammar::detail::{Citing, Delivery};
use grammar::repository::SpecTrailer;
use grammar::spec_line::SpecLine;
use pipeline::{Stepping, Walk};

use crate::cli::request::Detail;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cites(Vec<Citation>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Citation {
    detail: Detail,
    delivery: Delivery,
}

#[derive(Debug, Default)]
struct Joining(Vec<Citation>);

impl Stepping for Joining {
    type Item = Citation;

    fn stepped(self, cited: Citation) -> Joining {
        Joining(Citation::joined(self.0, cited))
    }
}

impl Cites {
    pub fn read(messages: &[CommitMessage]) -> Cites {
        let trailers = messages.iter().flat_map(|message| SpecTrailer::each(message.as_ref()));
        let cited = trailers.flat_map(|trailer| trailer.cited());
        Cites(Walk::stepped(Joining::default(), cited.map(|each| each.made())).0)
    }

    pub fn first(&self) -> Option<&Detail> {
        self.0.first().map(|citation| &citation.detail)
    }

    pub fn respelled(&self, body: &PullBody) -> Option<PullBody> {
        self.first()?;
        Some(PullBody::generated(&self.line())).filter(|respelled| respelled != body)
    }

    pub fn line(&self) -> SpecLine<'_> {
        SpecLine::new(self.0.iter().filter_map(|citation| citation.detail.cited(citation.delivery)).collect())
    }
}

impl Citation {
    fn joined(held: Vec<Citation>, cited: Citation) -> Vec<Citation> {
        if held.iter().any(|earlier| earlier.detail == cited.detail) {
            held.into_iter().map(|earlier| earlier.parted(&cited)).collect()
        } else {
            held.into_iter().chain([cited]).collect()
        }
    }

    fn parted(self, cited: &Citation) -> Citation {
        let delivery = match cited.delivery {
            Delivery::Partial if self.detail == cited.detail => Delivery::Partial,
            Delivery::Complete | Delivery::Partial => self.delivery,
        };
        Citation { delivery, ..self }
    }
}

impl Citing<'_> for Citation {
    fn cited(project: &str, detail: NonZeroU32, delivery: Delivery) -> Citation {
        Citation { detail: <Detail as Citing<'_>>::cited(project, detail, delivery), delivery }
    }
}
