use std::borrow::Cow;
use std::fmt;
use std::iter;
use std::str::FromStr;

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

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
pub struct Message(String);

#[derive(Debug)]
enum Unescaping<'letters> {
    Going(&'letters [char], String),
    Done(Option<Message>),
}

#[derive(Arbitrary, Protocol, Clone, Debug, PartialEq, Eq)]
#[newtype(from = Annotation::new)]
#[protocol(name = "github-actions")]
pub struct Annotation {
    level: Level,
    message: Message,
}

impl Annotation {
    #[must_use]
    pub fn new(level: Level, message: Message) -> Annotation {
        Annotation { level, message }
    }
}

impl Message {
    #[must_use]
    pub fn said(shown: &impl fmt::Display) -> Message {
        Message(shown.to_string())
    }

    fn unescaped(letters: &[char]) -> Option<Message> {
        let walked = iter::successors(Some(Unescaping::Going(letters, String::new())), |step| match step {
            Unescaping::Going(rest, read) => Some(match rest {
                ['\n'] => Unescaping::Done(Some(Message(read.clone()))),
                ['%', '2', '5', tail @ ..] => Unescaping::Going(tail, format!("{read}%")),
                ['%', '0', 'D', tail @ ..] => Unescaping::Going(tail, format!("{read}\r")),
                ['%', '0', 'A', tail @ ..] => Unescaping::Going(tail, format!("{read}\n")),
                ['%' | '\n', ..] | [] => Unescaping::Done(None),
                [letter, tail @ ..] => Unescaping::Going(tail, format!("{read}{letter}")),
            }),
            Unescaping::Done(_) => None,
        });
        match walked.last()? {
            Unescaping::Done(message) => message,
            Unescaping::Going(..) => None,
        }
    }
}

impl FromStr for Annotation {
    type Err = Unannotated;

    fn from_str(line: &str) -> Result<Annotation, Unannotated> {
        let read = Level::VARIANTS.iter().find_map(|level| {
            let command = format!("::{level}::");
            let escaped = line.get(command.len()..).filter(|_rest| line.get(..command.len()) == Some(&command))?;
            let letters: Vec<char> = escaped.chars().collect();
            Message::unescaped(&letters).map(|message| Annotation { level: *level, message })
        });
        read.ok_or(Unannotated)
    }
}

impl fmt::Display for Annotation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "::{}::", self.level)?;
        let escaped: String = self
            .message
            .0
            .chars()
            .map(|letter| match letter {
                '%' => Cow::Borrowed("%25"),
                '\r' => Cow::Borrowed("%0D"),
                '\n' => Cow::Borrowed("%0A"),
                other => Cow::Owned(other.to_string()),
            })
            .collect();
        writeln!(formatter, "{escaped}")
    }
}
