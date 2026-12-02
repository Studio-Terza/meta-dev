use std::path::{Path, PathBuf};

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bounds {
    worktree: PathBuf,
    roots: Vec<PathBuf>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Record {
    User {
        #[serde(rename = "parentUuid")]
        parent: Option<Uuid>,
        #[serde(rename = "isCompactSummary", default)]
        compacted: Compacted,
        message: Message,
    },
    Attachment {
        attachment: Attachment,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Attachment {
    QueuedCommand {
        prompt: Lenient<String>,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, serde::Deserialize)]
struct Message {
    content: Lenient<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Summary;

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(from = "bool")]
struct Compacted(Option<Summary>);

#[derive(Debug)]
enum Heard {
    Briefed(Briefed),
    Summary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Since {
    Start,
    Summary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Voice {
    Outside,
    Lead,
    Teammate,
}

#[derive(Debug)]
struct Relayed(Vec<String>);

#[derive(Debug, Default)]
pub struct Briefed {
    worktree: Option<PathBuf>,
    shared: Vec<PathBuf>,
}

impl Bounds {
    const DEVICE: &'static str = "/dev/null";

    pub fn briefed<F: Files, S: Store>(
        ground: &Ground<'_, F, S>,
        session: &SessionId,
        agent: &AgentId,
    ) -> Result<Bounds, Since> {
        let records: Vec<String> = ground
            .files()
            .read_text(&ground.subagent(session, agent))
            .ignoring(Ignored::Unbriefed)
            .map_or_default(|text| Lines::from(text.as_ref()).into_iter().collect());
        let heard = records.iter().rev().find_map(|line| {
            let record: Record = Json::read(line).ignoring(Ignored::Unbriefed)?;
            record.heard()
        });
        let briefed = match heard.ok_or(Since::Start)? {
            Heard::Briefed(briefed) => briefed,
            Heard::Summary => return Err(Since::Summary),
        };
        let worktree = briefed.worktree.ok_or(Since::Start)?;
        let fixed = ground.scratchpad(session).into_iter().chain([PathBuf::from(Self::DEVICE)]);
        let roots = [worktree.clone()].into_iter().chain(briefed.shared).chain(fixed).collect();
        Ok(Bounds { worktree, roots })
    }

    pub fn outside<'path>(&self, path: &'path Path) -> Option<&'path Path> {
        (!self.roots.iter().any(|root| path.starts_with(root))).then_some(path)
    }

    pub fn worktree(&self) -> &Path {
        &self.worktree
    }
}

impl Record {
    fn heard(self) -> Option<Heard> {
        let briefed = match self {
            Record::User { compacted: Compacted(Some(Summary)), .. } => return Some(Heard::Summary),
            Record::User { parent: None, message, compacted: Compacted(None) } => {
                Briefed::told(message.content.read()?)
            }
            Record::User { parent: Some(_), message, compacted: Compacted(None) } => {
                Briefed::heard(Relayed::from(message.content.read()?))
            }
            Record::Attachment { attachment: Attachment::QueuedCommand { prompt } } => {
                Briefed::heard(Relayed::from(prompt.read()?))
            }
            Record::Attachment { attachment: Attachment::Other } | Record::Other => None,
        };
        briefed.map(Heard::Briefed)
    }
}

impl From<bool> for Compacted {
    fn from(summary: bool) -> Compacted {
        Compacted(summary.then_some(Summary))
    }
}

impl Voice {
    const LEAD: &'static str = "team-lead";

    fn of(sender: &str) -> Voice {
        if sender == Self::LEAD { Voice::Lead } else { Voice::Teammate }
    }
}

impl From<&String> for Relayed {
    fn from(body: &String) -> Relayed {
        let (_voice, lead) =
            Lines::from(body.as_str()).into_iter().fold((Voice::Outside, Vec::new()), |(voice, lead), line| {
                match (voice, Envelope::read(&line)) {
                    (Voice::Outside, Some(Envelope::Opens(sender))) => (Voice::of(sender), lead),
                    (Voice::Lead | Voice::Teammate, Some(Envelope::Closes)) => (Voice::Outside, lead),
                    (Voice::Lead, Some(Envelope::Opens(_)) | None) => (voice, lead.into_iter().chain([line]).collect()),
                    (Voice::Teammate, Some(Envelope::Opens(_)) | None)
                    | (Voice::Outside, Some(Envelope::Closes) | None) => (voice, lead),
                }
            });
        Relayed(lead)
    }
}

impl IntoIterator for Relayed {
    type Item = String;
    type IntoIter = std::vec::IntoIter<String>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl Briefed {
    pub fn told(body: &str) -> Option<Briefed> {
        Briefed::heard(Lines::from(body))
    }

    fn heard(lines: impl IntoIterator<Item = String>) -> Option<Briefed> {
        let briefed = lines.into_iter().fold(Briefed::default(), |briefed, line| match Bound::read(&line) {
            Some(Bound::Worktree(path)) => Briefed { worktree: Some(PathBuf::from(path)), ..briefed },
            Some(Bound::Shared(path)) => {
                Briefed { shared: briefed.shared.into_iter().chain([PathBuf::from(path)]).collect(), ..briefed }
            }
            None => briefed,
        });
        briefed.worktree.is_some().then_some(briefed)
    }
}
