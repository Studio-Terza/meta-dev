use file_ports::Text;
use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;

use crate::lines::Lines;
use crate::{Grammar, Prefixed, Unlexed, Unread, Whole};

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
enum Fence {
    #[token("---")]
    Fence,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Mention {
    #[regex("[0-9a-f]{8}", |lexer| Text::from(lexer.slice()), priority = 9)]
    Short(Text),
    #[regex("[A-Za-z0-9_]+", priority = 6)]
    Word,
    #[regex("\"[^\"\n]+\"", |lexer| lexer.slice().get(1..lexer.slice().len().saturating_sub(1)).map(Text::from), priority = 6)]
    Quoted(Text),
    #[regex(".", priority = 1)]
    Other,
    #[token("\n")]
    Break,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub name: Text,
    pub description: Text,
    pub kind: Text,
    pub body: Text,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Citations {
    pub shorts: Vec<Text>,
    pub quoted: Vec<Text>,
}

impl Grammar for Memory {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Memory, Unread> {
        let fenced = |line: &Text| Whole::exactly(line).map(|[Fence::Fence]| Fence::Fence);
        let lines: Vec<Text> = Lines::from(text).into_iter().collect();
        let (opening, rest) = lines.split_first().ok_or(Unread)?;
        fenced(opening).ok_or(Unread)?;
        let closing = rest.iter().position(|line| fenced(line).is_some()).ok_or(Unread)?;
        let (front, below) = rest.split_at(closing);
        let keyed: Vec<Prefixed<Key>> = front.iter().filter_map(Whole::prefixed).collect();
        let last = |key: Key| {
            let said = keyed.iter().rev().find(|prefixed| prefixed.token == key);
            said.map(|prefixed| prefixed.rest.clone()).ok_or(Unread)
        };
        let body: Vec<String> = below.iter().skip(1).map(|line| format!("{line}\n")).collect();
        Ok(Memory {
            name: last(Key::Name)?,
            description: last(Key::Description)?,
            kind: last(Key::Kind)?,
            body: Text::new(body.concat()),
        })
    }
}

impl Grammar for Citations {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Citations, Unread> {
        let mentions: Vec<Mention> =
            Mention::lexer(text.as_ref()).filter_map(|lexed| lexed.ignoring(Unlexed::NotThisGrammar)).collect();
        let shorts = mentions.iter().filter_map(|mention| match mention {
            Mention::Short(short) => Some(short.clone()),
            Mention::Word | Mention::Quoted(_) | Mention::Other | Mention::Break => None,
        });
        let quoted = mentions.iter().filter_map(|mention| match mention {
            Mention::Quoted(quoted) => Some(quoted.clone()),
            Mention::Short(_) | Mention::Word | Mention::Other | Mention::Break => None,
        });
        Ok(Citations { shorts: shorts.collect(), quoted: quoted.collect() })
    }
}
