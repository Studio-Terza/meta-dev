use json_derive::Foreign;
use logos::Logos;

use crate::lines::Lines;
use crate::{Grammar, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    #[regex("name: ")]
    Name,
    #[regex("description: ")]
    Description,
    #[regex("[ ]+type: ")]
    Kind,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Mention {
    #[regex("[0-9a-f]{8}", priority = 9)]
    Short,
    #[regex("[A-Za-z0-9_]+", priority = 6)]
    Word,
    #[regex("\"[^\"\n]+\"", priority = 6)]
    Quoted,
    #[regex(".", priority = 1)]
    Other,
    #[token("\n")]
    Break,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub name: String,
    pub description: String,
    pub kind: String,
    pub body: String,
}

#[derive(Foreign, Clone, Debug, Default, PartialEq, Eq)]
pub struct Citations<'text> {
    pub shorts: Vec<&'text str>,
    pub quoted: Vec<&'text str>,
}

#[derive(Debug, Default)]
struct Fronted {
    name: Option<String>,
    description: Option<String>,
    kind: Option<String>,
}

impl Memory {
    const FENCE: &'static str = "---";
}

impl Grammar<'_> for Memory {
    type Unread = Unread;

    fn parsed(text: &str) -> Result<Memory, Unread> {
        let lines: Vec<String> = Lines::from(text).into_iter().collect();
        let (opening, rest) = lines.split_first().ok_or(Unread)?;
        let closing = rest.iter().position(|line| line == Memory::FENCE).ok_or(Unread)?;
        let (front, below) = rest.split_at(closing);
        let read = front.iter().map(|line| Fronted::from(line.as_str()));
        let fronted =
            (opening == Memory::FENCE).then(|| read.reduce(Fronted::joined).unwrap_or_default()).ok_or(Unread)?;
        let body = below.iter().skip(1).flat_map(|line| [line.as_str(), "\n"]).collect::<Vec<&str>>().concat();
        Ok(Memory {
            name: fronted.name.ok_or(Unread)?,
            description: fronted.description.ok_or(Unread)?,
            kind: fronted.kind.ok_or(Unread)?,
            body,
        })
    }
}

impl Fronted {
    fn joined(self, later: Fronted) -> Fronted {
        Fronted {
            name: later.name.or(self.name),
            description: later.description.or(self.description),
            kind: later.kind.or(self.kind),
        }
    }
}

impl From<&str> for Fronted {
    fn from(line: &str) -> Fronted {
        let empty = Fronted::default();
        match Whole::prefixed::<Key>(line).map(|prefixed| (prefixed.token, prefixed.rest.to_owned())) {
            Some((Key::Name, name)) => Fronted { name: Some(name), ..empty },
            Some((Key::Description, description)) => Fronted { description: Some(description), ..empty },
            Some((Key::Kind, kind)) => Fronted { kind: Some(kind), ..empty },
            None => empty,
        }
    }
}

impl<'text> Grammar<'text> for Citations<'text> {
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<Citations<'text>, Unread> {
        let spanned = Mention::lexer(text).spanned();
        let cited: Vec<(Mention, &'text str)> = spanned
            .filter_map(|(mention, span)| match mention {
                Ok(Mention::Short) => text.get(span).map(|short| (Mention::Short, short)),
                Ok(Mention::Quoted) => {
                    let inner = span.start.saturating_add(1)..span.end.saturating_sub(1);
                    text.get(inner).map(|quoted| (Mention::Quoted, quoted))
                }
                Ok(Mention::Word | Mention::Other | Mention::Break) | Err(()) => None,
            })
            .collect();
        let found = |wanted: Mention| {
            cited.iter().filter(|(mention, _found)| *mention == wanted).map(|(_mention, found)| *found).collect()
        };
        Ok(Citations { shorts: found(Mention::Short), quoted: found(Mention::Quoted) })
    }
}
