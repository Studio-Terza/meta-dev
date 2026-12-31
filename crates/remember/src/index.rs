use std::str::FromStr;

use console_ports::Shown;
use file_ports::{Location, Naming, Root, Text};
use grammar::{Unread, Whole};
use invariants::Ignoring;
use logos::Logos;
use machine::{Read, Refusal, Write};

use crate::ignored::Ignored;
use crate::said::Said;
use crate::tree::Tree;

#[derive(Debug)]
pub struct Index {
    folder: Root,
    names: Vec<Location>,
}

#[derive(json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
struct Front {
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
    const FILE: &'static str = "MEMORY.md";
    const MARKDOWN: &'static str = "md";
    const OPENING: &'static str = "# Memory\n\nWritten by the stop hook whenever the ruling tree in .meta/rulings.json \
                                   grows; an edit here is overwritten.\n\nThe owner's rulings, ideals first, each \
                                   with the short uuid and day of the newest message filed under it; the stop hook \
                                   quotes the words:\n";
    const FILES: &'static str = "\nMemory files:\n";

    pub fn new(folder: Root, listed: &[Location]) -> Index {
        let markdown = Some(Location::from(Index::MARKDOWN));
        let files = listed.iter().filter(|file| file.name(Naming::Extension) == markdown);
        let named = files.filter_map(|file| file.name(Naming::Whole));
        Index { folder, names: named.filter(|name| *name != Location::from(Index::FILE)).collect() }
    }

    pub fn reads(&self) -> Vec<Read> {
        self.names.iter().map(|name| Read::new(self.folder.joined(name))).collect()
    }

    pub fn written(&self, tree: &Tree, history: &[Said], read: Vec<Result<Text, Refusal>>) -> Write {
        let pointers = self.names.iter().zip(read).map(|(name, text)| Index::pointer(name, text).to_string());
        let files: String = pointers.collect();
        let listed = format!("{}{}{}{files}", Index::OPENING, tree.summits(history), Index::FILES);
        Write::new(self.folder.joined(&Location::from(Index::FILE)), Text::new(listed))
    }

    fn pointer(name: &Location, read: Result<Text, Refusal>) -> Shown {
        let file = name.display();
        let front = read.ignoring(Ignored::Unfronted).and_then(|text| text.parsed().ignoring(Ignored::Unfronted));
        match front {
            Some(Front { name: called, description }) => {
                Shown::said(format_args!("- [{called}]({file}) — {description}\n"))
            }
            None => Shown::said(format_args!("- [{file}]({file})\n")),
        }
    }
}
