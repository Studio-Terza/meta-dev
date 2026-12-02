use std::fmt;

use grammar::Grammar;
use grammar::workflow::{Annotated, Severity};
use newtype::{Arbitrary, Newtype};

#[derive(Arbitrary, strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub enum Level {
    Notice,
    Warning,
    Error,
}

#[derive(Newtype, Arbitrary, Clone, Debug, PartialEq, Eq)]
pub struct Message(String);

#[derive(Arbitrary, Clone, Debug, PartialEq, Eq)]
#[newtype(from = Annotation::new)]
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
        let Annotated { severity, message } = Annotated::read(line)?;
        let level = match severity {
            Severity::Notice => Level::Notice,
            Severity::Warning => Level::Warning,
            Severity::Error => Level::Error,
        };
        Some(Annotation { level, message: Message(message) })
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
