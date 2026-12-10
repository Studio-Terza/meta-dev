use std::fmt;
use std::str::FromStr;

pub struct Prose(Words);

pub struct Token(Words);

pub struct Words(String);

impl fmt::Display for Prose {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "said {}", self.0.0)
    }
}

impl fmt::Display for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.0)
    }
}

impl FromStr for Token {
    type Err = fmt::Error;

    fn from_str(text: &str) -> Result<Token, fmt::Error> {
        Ok(Token(Words(text.to_owned())))
    }
}

pub trait Display {
    fn shown(&self) -> Words;
}

impl Display for [Words; 2] {
    fn shown(&self) -> Words {
        Words(String::new())
    }
}
