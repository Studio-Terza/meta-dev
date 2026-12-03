use std::fmt;
use std::iter;
use std::str::FromStr;

use newtype::{Arbitrary, Enumerated, Newtype};
use port_core::Protocol;

#[derive(Debug, thiserror::Error)]
#[error("not a workflow annotation line of the form ::level::message")]
pub struct Unannotated;

#[derive(Arbitrary, strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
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
            let command = format!("::{}::", <&'static str>::from(*level));
            let escaped = line.get(command.len()..).filter(|_rest| line.get(..command.len()) == Some(&command))?;
            let letters: Vec<char> = escaped.chars().collect();
            Message::unescaped(&letters).map(|message| Annotation { level: *level, message })
        });
        read.ok_or(Unannotated)
    }
}

impl fmt::Display for Annotation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let level: &'static str = self.level.into();
        write!(formatter, "::{level}::")?;
        self.message.0.chars().try_for_each(|letter| match letter {
            '%' => formatter.write_str("%25"),
            '\r' => formatter.write_str("%0D"),
            '\n' => formatter.write_str("%0A"),
            other => write!(formatter, "{other}"),
        })?;
        writeln!(formatter)
    }
}
