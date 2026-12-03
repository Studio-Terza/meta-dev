use std::fmt;
use std::str::FromStr;

use gh_ports::{CommitMessage, PullBody};
use grammar::Grammar;
use grammar::detail::{Cited, Delivery};
use grammar::lines::{KeptLines, Lines};
use grammar::repository::SpecTrailer;
use grammar::spec_line::SpecLine;
use newtype::Wrapping;

use crate::cli::request::Detail;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cites(Vec<Citation>);

#[derive(Debug, thiserror::Error)]
#[error("a spec line reads spec: followed by project#Dn citations, each optionally marked (part)")]
pub struct Unspelled;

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
        let written = body.inner().as_str();
        let first = Lines::from(written).into_iter().next().unwrap_or_default();
        let kept: Vec<String> = KeptLines::from(written).into_iter().collect();
        let rest = match SpecLine::read(&first) {
            Some(_spelled) => kept.get(1..).unwrap_or_default().concat(),
            None => format!("\n{written}"),
        };
        Some(PullBody::new(format!("{self}\n{rest}"))).filter(|respelled| respelled != body)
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

impl FromStr for Cites {
    type Err = Unspelled;

    fn from_str(line: &str) -> Result<Cites, Unspelled> {
        let read = SpecLine::read(line).ok_or(Unspelled)?;
        Ok(Cites(read.cited().iter().copied().map(Citation::from).fold(Vec::new(), Citation::joined)))
    }
}

impl fmt::Display for Cites {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("spec: ")?;
        self.0.iter().enumerate().try_for_each(|(at, Citation { detail, delivery })| {
            let comma = if at == 0 { "" } else { ", " };
            write!(formatter, "{comma}{detail}{delivery}")
        })
    }
}
