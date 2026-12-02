use std::fmt;

use newtype::{Arbitrary, Enumerated, Newtype};
use port_core::Protocol;

#[derive(Arbitrary, strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub enum Level {
    Notice,
    Warning,
    Error,
}

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
pub struct Message(String);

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

    #[must_use]
    pub fn read(line: &str) -> Option<Annotation> {
        Level::VARIANTS.iter().find_map(|level| {
            let command = format!("::{}::", <&'static str>::from(*level));
            let escaped = line.get(command.len()..).filter(|_rest| line.get(..command.len()) == Some(&command))?;
            let letters: Vec<char> = escaped.chars().collect();
            Message::unescaped(&letters, String::new()).map(|message| Annotation { level: *level, message })
        })
    }
}

impl Message {
    fn unescaped(rest: &[char], read: String) -> Option<Message> {
        let (said, tail) = match rest {
            ['\n'] => return Some(Message(read)),
            ['%', '2', '5', tail @ ..] => ('%', tail),
            ['%', '0', 'D', tail @ ..] => ('\r', tail),
            ['%', '0', 'A', tail @ ..] => ('\n', tail),
            ['%' | '\n', ..] | [] => return None,
            [letter, tail @ ..] => (*letter, tail),
        };
        Message::unescaped(tail, format!("{read}{said}"))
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
