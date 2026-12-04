use invariants::Ignoring;
use json_ports::{JsonFailure, Object};

use super::classified::Classified;
use super::closing::Closing;
use super::said::{Block, Hears, Recognised, Said, Spoken};
use super::stamp::Stamp;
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

#[derive(Debug)]
enum Written {
    Text { text: Body },
    Thinking,
    ToolUse { stopped: Option<TaskId>, tool: Option<Tool> },
}

#[derive(Debug, serde::Deserialize)]
struct Targeted {
    #[serde(alias = "file_path", alias = "path", alias = "pattern", alias = "url", alias = "query")]
    command: Option<Body>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "name")]
enum Used {
    TaskStop {
        input: Stopping,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, serde::Deserialize)]
struct Stopping {
    task_id: TaskId,
}

#[derive(strum::EnumString, Clone, Copy, Debug)]
#[strum(serialize_all = "snake_case")]
enum Tag {
    Text,
    Thinking,
    ToolUse,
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
    const DELIVERY: &'static str = "isApiErrorMessage";
    const MESSAGE: &'static str = "message";
    const PLACE: &'static str = "cwd";

    pub fn read(entry: Object<'_>) -> Result<Assistant, JsonFailure> {
        let delivery = entry.present(Self::DELIVERY).map_or_else(|| Ok(Delivery::default()), Object::whole)?;
        let place = entry.field(Self::PLACE).ignoring(Ignored::Unplaced);
        let message = Message::read(entry.required(Self::MESSAGE)?)?;
        Ok(Assistant { stamp: entry.whole()?, delivery, place, message })
    }

    pub fn steps(&self) -> Vec<Step> {
        let Message { id, model, usage, content, .. } = &self.message;
        let real = model.synthetic.is_none() && self.delivery.0.is_none();
        let tools = content.iter().filter_map(Block::tool).collect();
        let called = |(message, spent): (&MessageId, &Usage)| {
            self.stamp.called(message.clone(), model.name.clone(), *spent, tools, self.place.clone())
        };
        let call = id.as_ref().zip(usage.as_ref()).filter(|_spent| real).map(called).map(Step::Called);
        let forked = self.stamp.parent().is_none().then(|| Step::Opened(self.stamp.opened(Trigger::Forked)));
        call.map_or_default(|made| forked.into_iter().chain([made]).collect())
    }

    pub fn closing(&self) -> Closing {
        match self.message.reason {
            Some(Reason::EndTurn | Reason::StopSequence) => Closing::Ends,
            Some(Reason::Other) | None => Closing::Leaves,
        }
    }
}

impl Message {
    const ID: &'static str = "id";
    const MODEL: &'static str = "model";
    const USAGE: &'static str = "usage";
    const CONTENT: &'static str = "content";
    const REASON: &'static str = "stop_reason";

    fn read(message: Object<'_>) -> Result<Message, JsonFailure> {
        let content: Vec<Block<Written>> =
            message.required(Self::CONTENT)?.each()?.into_iter().map(Block::read).collect::<Result<_, _>>()?;
        let reason = message.field(Self::REASON).ignoring(Ignored::NotKnown).flatten();
        let id = message.field(Self::ID).ignoring(Ignored::Unspent);
        let usage = message.field(Self::USAGE).ignoring(Ignored::Unspent);
        Ok(Message { id, model: message.field(Self::MODEL)?, usage, content, reason })
    }
}

impl Written {
    const TEXT: &'static str = "text";
    const ID: &'static str = "id";
    const NAME: &'static str = "name";
    const INPUT: &'static str = "input";

    fn tool(block: Object<'_>) -> Option<Tool> {
        let id: ToolUseId = block.field(Self::ID).ignoring(Ignored::NotKnown)?;
        let name: ToolName = block.field(Self::NAME).ignoring(Ignored::NotKnown)?;
        let target =
            block.present(Self::INPUT).and_then(|input| input.whole::<Targeted>().ignoring(Ignored::Untargeted));
        Some(Tool::new(id, name, target.and_then(|targeted| targeted.command)))
    }
}

impl Spoken for Written {
    fn said(self) -> Said {
        match self {
            Written::Text { text } => Said::Text(text),
            Written::Thinking | Written::ToolUse { .. } => Said::Silent,
        }
    }
}

impl Recognised for Written {
    fn recognised(block: Object<'_>) -> Option<Written> {
        let tag: Tag = block.tag(Object::TYPE)?.parse().ignoring(Ignored::NotKnown)?;
        match tag {
            Tag::Text => block.field(Self::TEXT).ignoring(Ignored::NotKnown).map(|text| Written::Text { text }),
            Tag::Thinking => Some(Written::Thinking),
            Tag::ToolUse => Some(Written::ToolUse {
                stopped: block.whole().ignoring(Ignored::Unstopped).and_then(Used::stopped),
                tool: Written::tool(block),
            }),
        }
    }
}

impl Used {
    fn stopped(self) -> Option<TaskId> {
        match self {
            Used::TaskStop { input } => Some(input.task_id),
            Used::Other => None,
        }
    }
}

impl Block<Written> {
    fn stopped(&self) -> Option<TaskId> {
        match self {
            Block::Known(Written::ToolUse { stopped, .. }) => stopped.clone(),
            Block::Known(Written::Text { .. } | Written::Thinking) | Block::Unknown(_) => None,
        }
    }

    fn tool(&self) -> Option<Tool> {
        match self {
            Block::Known(Written::ToolUse { tool, .. }) => tool.clone(),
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
