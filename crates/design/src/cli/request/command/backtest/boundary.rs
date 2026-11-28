use grammar::lines::Lines;
use invariants::Ignoring;
use json_ports::Json;
use serde::Deserialize;
use transcript_ports::{Body, Instant, Uuid};

use crate::cli::request::ignored::Ignored;

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum Entry {
    #[serde(rename = "user")]
    User { message: Message, timestamp: Instant },
    #[serde(rename = "assistant")]
    Assistant { message: Message },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
struct Message {
    content: Content,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Content {
    Said(String),
    Blocks(Vec<Block>),
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum Block {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(other)]
    Other,
}

#[derive(Debug)]
pub struct Logged {
    said: Body,
    at: Instant,
    injected: String,
}

#[derive(Debug, Default)]
pub struct Log {
    last: Option<Body>,
    stops: Vec<Logged>,
}

#[derive(Debug, Deserialize)]
pub struct Pair {
    answer_uuid: Uuid,
    question: Body,
}

impl Log {
    const INJECTED: &'static str = "Earlier owner words bearing on this:\n";
    const ESCAPED: &'static str = "Earlier owner words bearing on this:";
    const LEAD: &'static str = "\"type\":\"assistant\"";

    pub fn read(log: &str) -> Log {
        Lines::from(log)
            .into_iter()
            .filter(|line| line.contains(Log::ESCAPED) || line.contains(Log::LEAD))
            .filter_map(|line| Json::read::<Entry>(&line).ignoring(Ignored::Unlogged))
            .fold(Log::default(), Log::heard)
    }

    pub fn stops(&self) -> &[Logged] {
        &self.stops
    }

    fn heard(self, entry: Entry) -> Log {
        match entry {
            Entry::Assistant { message } => Log { last: message.content.written().or(self.last), ..self },
            Entry::User { message: Message { content: Content::Said(text) }, timestamp } => {
                self.injected(text, timestamp)
            }
            Entry::User { .. } | Entry::Other => self,
        }
    }

    fn injected(mut self, text: String, at: Instant) -> Log {
        let injected = Some(text).filter(|said| said.contains(Log::INJECTED));
        let stop = self.last.clone().zip(injected).map(|(said, quotes)| Logged { said, at, injected: quotes });
        self.stops.extend(stop);
        self
    }
}

impl Logged {
    pub fn said(&self) -> &Body {
        &self.said
    }

    pub fn at(&self) -> &Instant {
        &self.at
    }

    pub fn quoted<'uuid>(&self, uuid: &'uuid Uuid) -> Option<&'uuid Uuid> {
        self.injected.contains(&format!("\n{uuid} ")).then_some(uuid)
    }
}

impl Pair {
    pub fn read(text: &str) -> Vec<Pair> {
        Lines::from(text).into_iter().filter_map(|line| Json::read(&line).ignoring(Ignored::Unlogged)).collect()
    }

    pub fn answer(&self) -> &Uuid {
        &self.answer_uuid
    }

    pub fn question(&self) -> &Body {
        &self.question
    }
}

impl Content {
    fn written(self) -> Option<Body> {
        let texts: Vec<String> = match self {
            Content::Said(text) => vec![text],
            Content::Blocks(blocks) => blocks.into_iter().filter_map(Block::text).collect(),
        };
        texts.first().and_then(|_first| Body::try_new(texts.join("\n")).ignoring(Ignored::Unlogged))
    }
}

impl Block {
    fn text(self) -> Option<String> {
        match self {
            Block::Text { text } => Some(text),
            Block::Other => None,
        }
    }
}
