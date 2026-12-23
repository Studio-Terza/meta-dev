use std::fmt::Display;

#[derive(Clone, Default)]
pub struct Word(String);

impl Word {
    pub const LONGEST: Word = Word(String::new());

    pub fn told(said: &impl Display) -> Word {
        Word(format!("{said}\n"))
    }
}

impl From<&str> for Word {
    fn from(text: &str) -> Word {
        Word(text.get(..20).unwrap_or(text).to_owned())
    }
}
