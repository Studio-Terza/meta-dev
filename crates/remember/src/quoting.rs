use std::fmt;

use claude_ports::Prompt;
use file_ports::Location;
use json_derive::{Foreign, Shaped};
use transcript_ports::{Body, Uuid};

use crate::said::{Quote, Said};
use crate::task::Task;

#[derive(Foreign, Shaped, serde::Deserialize, Clone, Debug)]
pub struct Picked {
    uuid: Uuid,
    quote: Body,
}

#[derive(Debug)]
pub struct Passages(Vec<Said>);

impl Passages {
    pub fn new(read: Vec<Said>) -> Passages {
        Passages(read)
    }

    pub fn selecting(&self, stopped: &impl fmt::Display, scratch: &Location) -> Option<Prompt<Picked>> {
        self.0.first().map(|_first| Task::Selecting.about(stopped, &self.0, scratch))
    }

    pub fn quoted(&self, listed: &[Picked]) -> Vec<Quote> {
        listed.iter().filter_map(|pick| self.0.iter().find_map(|said| said.quoted(&pick.uuid, &pick.quote))).collect()
    }
}
