#[derive(Default)]
pub struct Word(String);

pub struct Pair {
    pub first: String,
    pub second: Word,
}

impl Word {
    pub fn new(text: String) -> Word {
        Word(text)
    }

    pub fn spelled(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Word {
    fn from(text: &str) -> Word {
        Word(text.to_owned())
    }
}
