use invariants::Ignoring;
use json_ports::{Json, JsonFailure, Lenient};
use newtype::Newtype;

use super::classified::Classified;
use super::closing::Closing;
use super::said::{Block, Hears, Said, Spoken};
use super::stamp::{Rooted, Stamp};
use crate::step::{MessageId, ModelName, Step, Tool, ToolName, ToolUseId, Trigger, Usage, WorkingDirectory};
use crate::{Authorship, Body, Ignored, Line, Skipped, TaskId, Unrecognised};

#[derive(Clone, Copy, Debug)]
struct Failed;

#[derive(Clone, Copy, Debug)]
struct Synthetic;

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(from = "bool")]
struct Delivery(Option<Failed>);

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(from = "String")]
struct Model {
    name: ModelName,
    synthetic: Option<Synthetic>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Written {
    Text { text: Body },
    Thinking,
    ToolUse(Used),
}

#[derive(Debug, serde::Deserialize)]
#[serde(from = "Using")]
struct Used {
    stopped: Option<TaskId>,
    tool: Option<Tool>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum Using {
    Stopping(Stop),
    Calling(Call),
}

#[derive(Debug, serde::Deserialize, strum::IntoStaticStr)]
#[serde(tag = "name")]
enum Stop {
    TaskStop { id: Option<Lenient<ToolUseId>>, input: Stopping },
}

#[derive(Debug, serde::Deserialize)]
struct Call {
    id: Option<Lenient<ToolUseId>>,
    name: Option<Lenient<ToolName>>,
    input: Option<Lenient<Targeted>>,
}

#[derive(Debug, serde::Deserialize)]
struct Targeted {
    #[serde(alias = "file_path", alias = "path", alias = "pattern", alias = "url", alias = "query")]
    command: Option<Body>,
}

#[derive(Debug, serde::Deserialize)]
struct Stopping {
    task_id: TaskId,
}

#[derive(Debug, serde::Deserialize)]
struct Answered {
    #[serde(rename = "isApiErrorMessage")]
    delivery: Option<Delivery>,
    cwd: Option<Lenient<WorkingDirectory>>,
    message: Sent,
}

#[derive(Debug, serde::Deserialize)]
struct Sent {
    id: Option<Lenient<MessageId>>,
    model: Model,
    usage: Option<Lenient<Usage>>,
    content: Vec<Block<Written>>,
    stop_reason: Option<Lenient<Reason>>,
}

#[derive(Clone, Copy, Debug, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Reason {
    EndTurn,
    StopSequence,
    #[serde(other)]
    Other,
}

#[derive(Debug)]
struct Message {
    id: Option<MessageId>,
    model: Model,
    usage: Option<Usage>,
    content: Vec<Block<Written>>,
    reason: Option<Reason>,
}

#[derive(Debug)]
pub(crate) struct Assistant {
    stamp: Stamp,
    delivery: Delivery,
    place: Option<WorkingDirectory>,
    message: Message,
}

#[derive(Debug)]
struct Answer {
    stamp: Stamp,
    delivery: Delivery,
    model: Model,
    stopped: Option<TaskId>,
}

impl Assistant {
    pub fn read(line: &str) -> Result<Assistant, JsonFailure> {
        let Answered { delivery, cwd, message } = Json::read(line)?;
        let place = cwd.and_then(|read| read.ignoring(Ignored::Unplaced));
        let stamp = Json::read(line)?;
        Ok(Assistant { stamp, delivery: delivery.unwrap_or_default(), place, message: Message::from(message) })
    }

    pub fn steps(&self) -> Vec<Step> {
        let Message { id, model, usage, content, .. } = &self.message;
        let real = model.synthetic.is_none() && self.delivery.0.is_none();
        let tools = content.iter().filter_map(Block::tool).collect();
        let called = |(message, spent): (&MessageId, &Usage)| {
            self.stamp.called(message.clone(), model.name.clone(), *spent, tools, self.place.clone())
        };
        let call = id.as_ref().zip(usage.as_ref()).filter(|_spent| real).map(called).map(Step::Called);
        let forked = match self.stamp.rooted() {
            Rooted::First => Some(Step::Opened(self.stamp.opened(Trigger::Forked))),
            Rooted::Later => None,
        };
        call.map_or_default(|made| forked.into_iter().chain([made]).collect())
    }

    pub fn closing(&self) -> Closing {
        match self.message.reason {
            Some(Reason::EndTurn | Reason::StopSequence) => Closing::Ends,
            Some(Reason::Other) | None => Closing::Leaves,
        }
    }
}

impl From<Sent> for Message {
    fn from(sent: Sent) -> Message {
        let Sent { id, model, usage, content, stop_reason } = sent;
        Message {
            id: id.and_then(|read| read.ignoring(Ignored::Unspent)),
            model,
            usage: usage.and_then(|read| read.ignoring(Ignored::Unspent)),
            content,
            reason: stop_reason.and_then(|read| read.ignoring(Ignored::NotKnown)),
        }
    }
}

impl From<Using> for Used {
    fn from(using: Using) -> Used {
        match using {
            Using::Stopping(stop) => {
                let name = ToolName::new(<&str>::from(&stop).to_owned());
                let Stop::TaskStop { id, input } = stop;
                let used = id.and_then(|read| read.ignoring(Ignored::NotKnown));
                Used { stopped: Some(input.task_id), tool: used.map(|known| Tool::new(known, name, None)) }
            }
            Using::Calling(Call { id, name, input }) => {
                let used = id.and_then(|read| read.ignoring(Ignored::NotKnown));
                let named = name.and_then(|read| read.ignoring(Ignored::NotKnown));
                let target = input.and_then(|targeted| targeted.ignoring(Ignored::Untargeted));
                let command = target.and_then(|targeted| targeted.command);
                let tool = used.zip(named).map(|(known, called)| Tool::new(known, called, command));
                Used { stopped: None, tool }
            }
        }
    }
}

impl Spoken for Written {
    fn said(self) -> Said {
        match self {
            Written::Text { text } => Said::Text(text),
            Written::Thinking | Written::ToolUse(_) => Said::Silent,
        }
    }
}

impl Block<Written> {
    fn stopped(&self) -> Option<TaskId> {
        match self {
            Block::Known(Written::ToolUse(Used { stopped, .. })) => stopped.clone(),
            Block::Known(Written::Text { .. } | Written::Thinking) | Block::Unknown(_) => None,
        }
    }

    fn tool(&self) -> Option<Tool> {
        match self {
            Block::Known(Written::ToolUse(Used { tool, .. })) => tool.clone(),
            Block::Known(Written::Text { .. } | Written::Thinking) | Block::Unknown(_) => None,
        }
    }
}

impl From<bool> for Delivery {
    fn from(failed: bool) -> Delivery {
        Delivery(failed.then_some(Failed))
    }
}

impl From<String> for Model {
    fn from(name: String) -> Model {
        let synthetic = (name == Model::SYNTHETIC).then_some(Synthetic);
        Model { name: ModelName::new(name), synthetic }
    }
}

impl Model {
    const SYNTHETIC: &str = "<synthetic>";

    fn spoke(self, stamp: Stamp, text: Body) -> Line {
        match self.synthetic {
            None => stamp.said(Authorship::Lead, text),
            Some(Synthetic) => Line::Skipped(Skipped::from(stamp)),
        }
    }
}

impl Delivery {
    fn spoke(self, model: Model, stamp: Stamp, text: Body) -> Line {
        match self.0 {
            None => model.spoke(stamp, text),
            Some(Failed) => Line::Skipped(Skipped::from(stamp)),
        }
    }
}

impl Hears for Answer {
    fn text(self, text: Body) -> Line {
        self.delivery.spoke(self.model, self.stamp, text)
    }

    fn silence(self) -> Line {
        let stamp = self.stamp;
        self.stopped.map_or_else(|| Line::Skipped(Skipped::from(stamp)), Line::Ended)
    }

    fn unrecognised(self, unrecognised: Unrecognised) -> Line {
        self.stamp.unrecognised(unrecognised)
    }
}

impl Message {
    fn heard(self, stamp: Stamp, delivery: Delivery) -> Line {
        let stopped = self.content.iter().find_map(Block::stopped);
        let said: Said = self.content.into_iter().map(Said::from).collect();
        said.heard(Answer { stamp, delivery, model: self.model, stopped })
    }
}

impl Classified for Assistant {
    fn line(self) -> Line {
        self.message.heard(self.stamp, self.delivery)
    }
}
