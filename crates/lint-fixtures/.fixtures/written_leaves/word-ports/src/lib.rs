use std::fmt::Display;

#[derive(Clone, Default)]
pub struct Word(String);

impl Word {
    pub const LONGEST: Word = Word(String::new());

    pub fn told(said: &impl Display) -> Word {
        Word(format!("{said}\n"))
    }

    pub fn halves(whole: &Word) -> Vec<Word> {
        whole.0.split_at(whole.0.len() / 2).into()
    }

    pub fn ended(&self) -> Word {
        Word::told(&self.0.trim_end_matches('.'))
    }

    pub fn quoted(&self) -> Word {
        let marked: String = self.0.chars().chain(['"']).collect();
        Word(marked)
    }
}

pub struct Digest([u8; 32]);

pub struct Pair {
    digests: [Digest; 2],
}

pub trait Spoken {
    fn spoken(&self) -> Word;
}

impl Spoken for Word {
    fn spoken(&self) -> Word {
        Word(format!("said {}", self.0))
    }
}

pub fn blank() -> Word {
    Word(" ".to_owned())
}

impl From<&str> for Word {
    fn from(text: &str) -> Word {
        Word(text.get(..20).unwrap_or(text).to_owned())
    }
}
