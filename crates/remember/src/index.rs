use std::str::FromStr;

use console_ports::Shown;
use file_ports::{Naming, Text};
use grammar::{Unread, Whole};
use invariants::Ignoring;
use logos::Logos;
use machine::{FileOf, Unparsed};

use crate::ignored::Ignored;
use crate::said::Said;
use crate::tree::Tree;

#[derive(Debug)]
pub struct Index(Shown);

#[derive(json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Front {
    name: Shown,
    description: Shown,
}

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
#[logos(skip "\n")]
enum Field {
    #[regex("name: [^\n]+", |name| name.slice().get(6..).map(Shown::said), allow_greedy = true)]
    Name(Shown),
    #[regex("description: [^\n]+", |told| told.slice().get(13..).map(Shown::said), allow_greedy = true)]
    Description(Shown),
    #[regex("[^\n]+", priority = 1, allow_greedy = true)]
    Other,
}

impl FromStr for Front {
    type Err = Unread;

    fn from_str(text: &str) -> Result<Front, Unread> {
        let fields: Vec<Field> = Whole::known(text).into_iter().filter(|field| *field != Field::Other).collect();
        match fields.as_slice() {
            [Field::Name(name), Field::Description(description), ..] => {
                Ok(Front { name: name.clone(), description: description.clone() })
            }
            _ => Err(Unread),
        }
    }
}

impl Index {
    pub const FILE: &'static str = "MEMORY.md";
    const OPENING: &'static str = "# Memory\n\nWritten by the stop hook whenever the ruling tree in .meta/rulings.json \
                                   grows; an edit here is overwritten.\n\nThe owner's rulings, ideals first, each \
                                   with the short uuid and day of the newest message filed under it; the stop hook \
                                   quotes the words:\n";
    const FILES: &'static str = "\nMemory files:\n";

    pub fn listing(files: Vec<FileOf<Front>>) -> Vec<FileOf<Front>> {
        let own = Some(Text::new(Index::FILE.to_owned()));
        files.into_iter().filter(|file| file.called::<Text>(Naming::Whole) != own).collect()
    }

    pub fn of(memories: &[FileOf<Front>], read: Vec<Result<Front, Unparsed<Unread>>>) -> Index {
        let pointers = memories.iter().zip(read).filter_map(|(memory, front)| {
            let file = memory.called::<Text>(Naming::Whole)?;
            Some(match front.ignoring(Ignored::Unfronted) {
                Some(Front { name, description }) => format!("- [{name}]({file}) — {description}\n"),
                None => format!("- [{file}]({file})\n"),
            })
        });
        Index(Shown::said(pointers.collect::<String>()))
    }

    pub fn written(&self, tree: &Tree, history: &[Said]) -> Text {
        Text::new(format!("{}{}{}{}", Index::OPENING, tree.summits(history), Index::FILES, self.0))
    }
}
