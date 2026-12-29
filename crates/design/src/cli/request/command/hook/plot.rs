use std::fmt;

use claude_ports::{Long, Model, Prompt};
use file_ports::{Location, Text};
use json_ports::{Decode, Json, JsonFailure, Shaped};
use machine::{Make, Read, Write};

use super::super::Ground;
use super::tree::Tree;
use crate::cli::request::Kept;

#[derive(Clone, Debug)]
pub struct Plot {
    scratch: Location,
    file: Location,
}

impl Plot {
    pub fn live(ground: &Ground) -> Plot {
        Plot { scratch: ground.kept(Kept::Agents), file: ground.kept(Kept::Tree) }
    }

    pub fn measured(ground: &Ground) -> Plot {
        Plot { file: ground.kept(Kept::Sapling), ..Plot::live(ground) }
    }

    pub fn make(&self) -> Make {
        Make::new(self.scratch.clone())
    }

    pub fn read(&self) -> Read {
        Read::new(self.file.clone())
    }

    pub fn written(&self, tree: &Tree) -> Result<Write, JsonFailure> {
        Json::Compact.written(tree).map(|json| Write::new(self.file.clone(), Text::new(json)))
    }

    pub fn prompt<Item: Decode + Shaped>(&self, asked: &impl fmt::Display, model: Model) -> Prompt<Item> {
        Prompt::new(asked, model, &self.scratch)
    }

    pub fn long<Item: Decode + Shaped>(&self, asked: &impl fmt::Display, model: Model) -> Long<Item> {
        Long::new(asked, model, &self.scratch)
    }
}
