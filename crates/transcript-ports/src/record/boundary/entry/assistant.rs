use json_ports::{Json, JsonFailure, Lenient, Text};
use newtype::Newtype;

use super::stamp::{Rooted, Stamp};
use crate::step::{MessageId, ModelName, Step, Tool, ToolName, ToolUseId, Trigger, Usage, WorkingDirectory};
use crate::{Authorship, Body, Line};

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
    Text {
        text: Body,
    },
    ToolUse(Used),
    #[serde(other)]
    Other,
}

#[derive(Debug, serde::Deserialize)]
struct Used {
    #[serde(default, deserialize_with = "Lenient::known")]
    id: Option<ToolUseId>,
    #[serde(default, deserialize_with = "Lenient::known")]
    name: Option<ToolName>,
    #[serde(default, deserialize_with = "Lenient::known")]
    input: Option<Targeted>,
}

#[derive(Debug, serde::Deserialize)]
struct Targeted {
    #[serde(alias = "file_path", alias = "path", alias = "pattern", alias = "url", alias = "query")]
    command: Option<Body>,
}

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Answered {
    #[serde(rename = "isApiErrorMessage")]
    delivery: Option<Delivery>,
    #[serde(default, deserialize_with = "Lenient::known")]
    cwd: Option<WorkingDirectory>,
    message: Message,
}

#[derive(Debug, serde::Deserialize)]
struct Message {
    #[serde(default, deserialize_with = "Lenient::known")]
    id: Option<MessageId>,
    model: Model,
    #[serde(default, deserialize_with = "Lenient::known")]
    usage: Option<Usage>,
    content: Vec<Written>,
}

#[derive(Debug)]
pub(crate) struct Assistant {
    stamp: Stamp,
    delivery: Delivery,
    place: Option<WorkingDirectory>,
    message: Message,
}

impl Assistant {
    pub fn read(line: &Text) -> Result<Assistant, JsonFailure> {
        let Answered { delivery, cwd, message } = line.decoded::<Json, _>()?;
        let stamp = line.decoded::<Json, _>()?;
        Ok(Assistant { stamp, delivery: delivery.unwrap_or_default(), place: cwd, message })
    }

    pub fn steps(&self) -> Vec<Step> {
        let Message { id, model, usage, content } = &self.message;
        let real = model.synthetic.is_none() && self.delivery.0.is_none();
        let tools = content.iter().filter_map(Written::tool).collect();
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

    pub fn line(self) -> Option<Line> {
        let Assistant { stamp, delivery, message: Message { model, content, .. }, .. } = self;
        let texts = content.into_iter().filter_map(|block| match block {
            Written::Text { text } => Some(text),
            Written::ToolUse(_) | Written::Other => None,
        });
        match (delivery.0, model.synthetic) {
            (None, None) => stamp.said(Authorship::Lead, Body::whole(texts)?),
            (Some(Failed), _) | (None, Some(Synthetic)) => None,
        }
    }
}

impl Written {
    fn tool(&self) -> Option<Tool> {
        match self {
            Written::ToolUse(Used { id, name, input }) => {
                let target = input.as_ref().and_then(|targeted| targeted.command.clone());
                id.clone().zip(name.clone()).map(|(known, called)| Tool::new(known, called, target))
            }
            Written::Text { .. } | Written::Other => None,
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
}
