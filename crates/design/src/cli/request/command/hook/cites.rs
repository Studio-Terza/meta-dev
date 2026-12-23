use file_ports::Text;
use gh_ports::PullBody;
use grammar::repository::SpecTrailer;
use grammar::spec_line::SpecLine;
use pipeline::{Stepping, Walk};

use crate::cli::request::Detail;
use crate::cli::request::cited::Delivered;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cites(Vec<Delivered>);

#[derive(Debug, Default)]
struct Joining(Vec<Delivered>);

impl Stepping for Joining {
    type Item = Delivered;

    fn stepped(self, cited: Delivered) -> Joining {
        Joining(Delivered::joined(self.0, cited))
    }
}

impl Cites {
    pub fn read(messages: &[Text]) -> Cites {
        let cited = messages.iter().flat_map(SpecTrailer::each).flat_map(|trailer| trailer.cited());
        Cites(Walk::stepped(Joining::default(), cited.map(|each| Delivered::from(&each))).0)
    }

    pub fn first(&self) -> Option<&Detail> {
        self.0.first().map(|citation| &citation.detail)
    }

    pub fn respelled(&self, body: &PullBody) -> Option<PullBody> {
        self.first()?;
        Some(PullBody::generated(&self.line())).filter(|respelled| respelled != body)
    }

    pub fn line(&self) -> SpecLine {
        SpecLine::new(self.0.iter().filter_map(|citation| citation.detail.cited(citation.delivery)).collect())
    }
}
