use std::fmt;

use claude_ports::{Long, Model, Prompt};
use file_ports::Text;
use json_ports::{Decode, Json, JsonFailure, Shaped};
use machine::{Make, Read, Write};
use newtype::Wrapping;

use super::super::Ground;
use super::tree::Tree;
use crate::cli::request::{Kept, Place};

#[derive(Clone, Debug)]
pub struct Plot {
    scratch: Place,
    file: Place,
}

impl Plot {
    pub fn live(ground: &Ground) -> Plot {
        Plot { scratch: ground.kept(Kept::Agents), file: ground.kept(Kept::Tree) }
    }

    pub fn measured(ground: &Ground) -> Plot {
        Plot { file: ground.kept(Kept::Sapling), ..Plot::live(ground) }
    }

    pub fn make(&self) -> Make {
        Make::new(self.scratch.file())
    }

    pub fn read(&self) -> Read {
        Read::new(self.file.file())
    }

    pub fn written(&self, tree: &Tree) -> Result<Write, JsonFailure> {
        Json::Compact.written(tree).map(|json| Write::new(self.file.file(), Text::new(json)))
    }

    pub fn prompt<Item: Decode + Shaped>(&self, asked: &impl fmt::Display, model: Model) -> Prompt<Item> {
        Prompt::new(asked, model, self.scratch.inner())
    }

    pub fn long<Item: Decode + Shaped>(&self, asked: &impl fmt::Display, model: Model) -> Long<Item> {
        Long::new(asked, model, self.scratch.inner())
    }
}
