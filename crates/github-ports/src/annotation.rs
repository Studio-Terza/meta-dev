use std::str::FromStr;
use std::{fmt, iter};

use newtype::Enumerated;
use newtype_derive::{Arbitrary, Newtype};
use port_derive::Protocol;

#[derive(Debug, thiserror::Error)]
#[error("not a workflow annotation line of the form ::level::message")]
pub struct Unannotated;

#[derive(Arbitrary, strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub enum Level {
    Notice,
    Warning,
    Error,
}

#[derive(Newtype, Arbitrary, derive_more::Display, Clone, Debug, PartialEq, Eq)]
#[display("{}", _0.chars().map(|letter| Escaped::from(letter).to_string()).collect::<String>())]
pub struct Message(String);

#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, Eq)]
enum Escaped {
    #[display("%25")]
    Percent,
    #[display("%0D")]
    Return,
    #[display("%0A")]
    Newline,
    #[display("{_0}")]
    Plain(char),
}

#[derive(Arbitrary, Protocol, derive_more::Display, Clone, Debug, PartialEq, Eq)]
#[display("::{level}::{message}\n")]
#[newtype(from = Annotation::new)]
#[protocol(name = "github-actions")]
pub struct Annotation {
    level: Level,
    message: Message,
}

impl Message {
    #[must_use]
    pub fn told(said: &impl fmt::Display) -> Message {
        Message(said.to_string())
    }
}

impl Annotation {
    #[must_use]
    pub fn new(level: Level, message: Message) -> Annotation {
        Annotation { level, message }
    }
}

impl From<char> for Escaped {
    fn from(letter: char) -> Escaped {
        match letter {
            '%' => Escaped::Percent,
            '\r' => Escaped::Return,
            '\n' => Escaped::Newline,
            other => Escaped::Plain(other),
        }
    }
}

impl FromStr for Annotation {
    type Err = Unannotated;

    fn from_str(line: &str) -> Result<Annotation, Unannotated> {
        let read = Level::every().into_iter().find_map(|level| {
            let command = format!("::{level}::");
            let escaped = line.get(command.len()..).filter(|_rest| line.get(..command.len()) == Some(&command))?;
            let letters: Vec<char> = escaped.chars().collect();
            let walked = iter::successors(Some((letters.as_slice(), String::new())), |(rest, read)| match rest {
                ['%', '2', '5', tail @ ..] => Some((tail, format!("{read}%"))),
                ['%', '0', 'D', tail @ ..] => Some((tail, format!("{read}\r"))),
                ['%', '0', 'A', tail @ ..] => Some((tail, format!("{read}\n"))),
                ['%' | '\n', ..] | [] => None,
                [letter, tail @ ..] => Some((tail, format!("{read}{letter}"))),
            });
            let (_end, read) = walked.last().filter(|(rest, _read)| *rest == ['\n'])?;
            Some(Annotation { level, message: Message(read) })
        });
        read.ok_or(Unannotated)
    }
}
