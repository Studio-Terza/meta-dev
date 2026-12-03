use gh_ports::{CommitMessage, PullBody};
use grammar::detail::{Cited, Delivery};
use grammar::repository::SpecTrailer;
use grammar::spec_line::SpecLine;

use crate::cli::request::Detail;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cites(Vec<Citation>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Citation {
    detail: Detail,
    delivery: Delivery,
}

impl Cites {
    pub fn read(messages: &[CommitMessage]) -> Cites {
        let trailers = messages.iter().flat_map(|message| SpecTrailer::each(message.as_ref()));
        let cited = trailers.flat_map(|trailer| Cited::each(trailer.value()));
        Cites(cited.map(Citation::from).fold(Vec::new(), Citation::joined))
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

impl From<Cited<'_>> for Citation {
    fn from(cited: Cited<'_>) -> Citation {
        Citation { detail: Detail::from(cited), delivery: cited.delivery() }
    }
}
