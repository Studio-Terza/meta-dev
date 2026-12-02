use file_ports::Location;

use design_messages::AgentId;
use file_ports::Files;
use grammar::Grammar;
use grammar::bound::{Bound, Envelope};
use grammar::lines::Lines;
use invariants::Ignoring;
use json_ports::{Json, Lenient};
use store_ports::Store;
use transcript_ports::{SessionId, Uuid};

use super::super::Ground;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Line, Place};
use json_ports::Switch;
use newtype::Wrapping;
use transcript_ports::Body;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bounds {
    worktree: Place,
    roots: Vec<Place>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Record {
    User {
        #[serde(rename = "parentUuid")]
        parent: Option<Uuid>,
        #[serde(rename = "isCompactSummary", default)]
        compacted: Switch,
        message: Message,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, serde::Deserialize)]
struct Message {
    content: Lenient<Body>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Voice {
    Outside,
    Lead,
    Teammate,
}

#[derive(Debug)]
struct Relayed(Vec<Line>);

#[derive(Debug, Default)]
pub struct Briefed {
    worktree: Option<Place>,
    shared: Vec<Place>,
}

impl Bounds {
    const DEVICE: &'static str = "/dev/null";

    pub fn briefed<F: Files, S: Store>(
        ground: &Ground<'_, F, S>,
        session: &SessionId,
        agent: &AgentId,
    ) -> Option<Bounds> {
        let text = ground.files().read_text(ground.subagent(session, agent).inner()).ignoring(Ignored::Unbriefed)?;
        let records: Vec<String> = Lines::from(text.read()).into_iter().collect();
        let briefed = records.iter().rev().find_map(|line| {
            let record: Record = Json::read(line).ignoring(Ignored::Unbriefed)?;
            record.briefed()
        })?;
        let worktree = briefed.worktree?;
        let fixed = ground.own(session).into_iter().chain([Place::new(Location::from(Self::DEVICE))]);
        let roots = [worktree.clone()].into_iter().chain(briefed.shared).chain(fixed).collect();
        Some(Bounds { worktree, roots })
    }

    pub fn outside<'place>(&self, place: &'place Place) -> Option<&'place Place> {
        self.roots.iter().find_map(|root| place.under(root)).map_or(Some(place), |_inside| None)
    }

    pub fn worktree(&self) -> &Place {
        &self.worktree
    }
}

impl Record {
    fn briefed(self) -> Option<Briefed> {
        match self {
            Record::User { parent: None, message, compacted: Switch::Off } => Briefed::told(message.content.read()?),
            Record::User { parent: Some(_), message, compacted: Switch::Off } => {
                Briefed::heard(Relayed::from(message.content.read()?))
            }
            Record::User { compacted: Switch::On, .. } | Record::Other => None,
        }
    }
}

impl Voice {
    const LEAD: &'static str = "team-lead";
}

impl From<&Body> for Relayed {
    fn from(body: &Body) -> Relayed {
        let (_voice, lead) =
            Lines::from(body.read()).into_iter().fold((Voice::Outside, Vec::new()), |(voice, lead), line| {
                match (voice, Envelope::read(&line)) {
                    (Voice::Outside, Some(Envelope::Opens(sender))) => {
                        (if sender == Voice::LEAD { Voice::Lead } else { Voice::Teammate }, lead)
                    }
                    (Voice::Lead | Voice::Teammate, Some(Envelope::Closes)) => (Voice::Outside, lead),
                    (Voice::Lead, Some(Envelope::Opens(_)) | None) => {
                        (voice, lead.into_iter().chain([Line::new(line)]).collect())
                    }
                    (Voice::Teammate, Some(Envelope::Opens(_)) | None)
                    | (Voice::Outside, Some(Envelope::Closes) | None) => (voice, lead),
                }
            });
        Relayed(lead)
    }
}

impl IntoIterator for Relayed {
    type Item = Line;
    type IntoIter = std::vec::IntoIter<Line>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl Briefed {
    pub fn told(body: &Body) -> Option<Briefed> {
        Briefed::heard(Lines::from(body.read()).into_iter().map(Line::new))
    }

    fn heard(lines: impl IntoIterator<Item = Line>) -> Option<Briefed> {
        let briefed = lines.into_iter().fold(Briefed::default(), |briefed, line| match Bound::read(line.inner()) {
            Some(Bound::Worktree(path)) => Briefed { worktree: Some(Place::new(Location::from(path))), ..briefed },
            Some(Bound::Shared(path)) => {
                let shared = briefed.shared.into_iter().chain([Place::new(Location::from(path))]).collect();
                Briefed { shared, ..briefed }
            }
            None => briefed,
        });
        briefed.worktree.is_some().then_some(briefed)
    }
}
