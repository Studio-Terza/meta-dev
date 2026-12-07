use derive::Foreign;
use logos::Logos;

use crate::lines::Lines;
use crate::{Grammar, Whole};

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
    fn read(text: &str) -> Option<Memory> {
        let lines: Vec<String> = Lines::from(text).into_iter().collect();
        let (opening, rest) = lines.split_first()?;
        let closing = rest.iter().position(|line| line == Memory::FENCE)?;
        let (front, below) = rest.split_at(closing);
        let fronted = (opening == Memory::FENCE)
            .then(|| front.iter().fold(Fronted::default(), |fronted, line| fronted.heard(line)))?;
        let body = below.iter().skip(1).fold(String::new(), |kept, line| format!("{kept}{line}\n"));
        Some(Memory { name: fronted.name?, description: fronted.description?, kind: fronted.kind?, body })
    }
}

impl Fronted {
    fn heard(self, line: &str) -> Fronted {
        match Whole::prefixed::<Key>(line).map(|prefixed| (prefixed.token, prefixed.rest.to_owned())) {
            Some((Key::Name, name)) => Fronted { name: Some(name), ..self },
            Some((Key::Description, description)) => Fronted { description: Some(description), ..self },
            Some((Key::Kind, kind)) => Fronted { kind: Some(kind), ..self },
            None => self,
        }
    }
}

impl<'text> Grammar<'text> for Citations<'text> {
    fn read(text: &'text str) -> Option<Citations<'text>> {
        let spanned = Mention::lexer(text).spanned();
        Some(spanned.fold(Citations::default(), |cited, (mention, span)| match mention {
            Ok(Mention::Short) => cited.heard(Mention::Short, text.get(span)),
            Ok(Mention::Quoted) => {
                let inner = span.start.saturating_add(1)..span.end.saturating_sub(1);
                cited.heard(Mention::Quoted, text.get(inner))
            }
            Ok(Mention::Word | Mention::Other | Mention::Break) | Err(()) => cited,
        }))
    }
}

impl<'text> Citations<'text> {
    fn heard(self, mention: Mention, found: Option<&'text str>) -> Citations<'text> {
        match (mention, found) {
            (Mention::Short, Some(short)) => {
                Citations { shorts: self.shorts.into_iter().chain([short]).collect(), ..self }
            }
            (Mention::Quoted, Some(quoted)) => {
                Citations { quoted: self.quoted.into_iter().chain([quoted]).collect(), ..self }
            }
            (Mention::Short | Mention::Quoted | Mention::Word | Mention::Other | Mention::Break, _found) => self,
        }
    }
}
