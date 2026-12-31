use json_ports::{Json, JsonFailure, Text};

use super::stamp::Stamp;
use crate::{Authorship, Body, Line};

#[derive(Clone, Copy, Debug)]
struct Failed;

#[derive(Clone, Copy, Debug)]
struct Synthetic;

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(from = "bool")]
struct Delivery(Option<Failed>);

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(from = "String")]
struct Model(Option<Synthetic>);

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Written {
    Text {
        text: Body,
    },
    #[serde(other)]
    Other,
}

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Answered {
    #[serde(rename = "isApiErrorMessage")]
    delivery: Option<Delivery>,
    message: Message,
}

#[derive(Debug, serde::Deserialize)]
struct Message {
    model: Model,
    content: Vec<Written>,
}

#[derive(Debug)]
pub(crate) struct Assistant {
    stamp: Stamp,
    delivery: Delivery,
    message: Message,
}

impl Assistant {
    pub fn read(line: &Text) -> Result<Assistant, JsonFailure> {
        let Answered { delivery, message } = line.decoded::<Json, _>()?;
        let stamp = line.decoded::<Json, _>()?;
        Ok(Assistant { stamp, delivery: delivery.unwrap_or_default(), message })
    }

    pub fn line(self) -> Option<Line> {
        let Assistant { stamp, delivery, message: Message { model, content } } = self;
        let texts = content.into_iter().filter_map(|block| match block {
            Written::Text { text } => Some(text),
            Written::Other => None,
        });
        match (delivery.0, model.0) {
            (None, None) => stamp.said(Authorship::Lead, Body::whole(texts)?),
            (Some(Failed), _) | (None, Some(Synthetic)) => None,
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
        Model((name == Model::SYNTHETIC).then_some(Synthetic))
    }
}

impl Model {
    const SYNTHETIC: &str = "<synthetic>";
}
