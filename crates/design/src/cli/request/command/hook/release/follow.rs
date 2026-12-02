use std::fmt;

use design_messages::{AgentId, PullNumber};
use dispatch_ports::Ran;
use gh_ports::{BodyEdit, BranchUpdate, CheckedOutPull, Compare, Compared, Described, Open, OpenPulls};
use invariants::Ignoring;
use newtype::Wrapping;
use timer_ports::Timeout;

use super::super::super::crew::{Asked, Cut, Tape};
use super::super::cites::Cites;
use super::super::subagent::Hub;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Followed {
    Updated(PullNumber),
    Behind(PullNumber),
}

#[derive(Debug)]
pub struct Owned {
    followed: Followed,
    agent: Option<AgentId>,
}

#[derive(Clone, Copy, Debug)]
pub struct Following<'used> {
    place: &'used Place,
}

impl<'used> Following<'used> {
    const QUICK: Timeout = Timeout::new(60);

    pub fn new(place: &'used Place) -> Following<'used> {
        Following { place }
    }

    pub fn followed(self, tape: &Tape<'_>) -> Result<Vec<Followed>, Asked> {
        let hub = Hub::new(self.place);
        let open = Cut::settled(hub.read(tape, &OpenPulls, ()))?.ignoring(Ignored::Unfollowed).unwrap_or_default();
        open.iter().map(|pull| self.updated(tape, hub, pull)).filter_map(Result::transpose).collect()
    }

    fn updated(self, tape: &Tape<'_>, hub: Hub<'_>, open: &Open) -> Result<Option<Followed>, Asked> {
        let compared = Cut::settled(hub.read(tape, &Compare::Behind { head: open.head() }, ()))?;
        let behind = compared.ignoring(Ignored::Uncompared).and_then(Compared::behind);
        behind
            .map(|_lacking| {
                let pull = open.number();
                let ran = tape.spoke(&BranchUpdate { pull }, self.place, Self::QUICK)?;
                Ok(match ran.as_ref().and_then(Ran::succeeded) {
                    Some(_updated) => {
                        hub.labelled(tape, pull)?;
                        Followed::Updated(pull)
                    }
                    None => Followed::Behind(pull),
                })
            })
            .transpose()
    }

    pub fn respelled(self, tape: &Tape<'_>) -> Result<Option<PullNumber>, Asked> {
        let hub = Hub::new(self.place);
        let viewed = Cut::settled(hub.read(tape, &CheckedOutPull, ()))?.ignoring(Ignored::Unrespelled);
        viewed.map_or(Ok(None), |described: Described| {
            let compared = Cut::settled(hub.read(tape, &Compare::Ahead { head: described.head() }, ()))?;
            let read = compared.ignoring(Ignored::Unrespelled);
            let body = read.and_then(|ahead| Cites::read(&ahead.messages()).respelled(described.body()));
            body.map(|respelled| {
                let pull = described.number();
                let edit = BodyEdit { pull, body: respelled.into_inner() };
                tape.spoke(&edit, self.place, Self::QUICK).map(|_ran| pull)
            })
            .transpose()
        })
    }
}

impl Followed {
    pub fn pull(self) -> PullNumber {
        match self {
            Followed::Updated(pull) | Followed::Behind(pull) => pull,
        }
    }

    pub fn owned(self, agent: Option<AgentId>) -> Owned {
        Owned { followed: self, agent }
    }
}

impl fmt::Display for Owned {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.followed {
            Followed::Updated(pull) => write!(formatter, "Updated #{pull}"),
            Followed::Behind(pull) => write!(formatter, "Behind #{pull}"),
        }?;
        self.agent.as_ref().map_or(Ok(()), |agent| write!(formatter, " → {agent}"))
    }
}
