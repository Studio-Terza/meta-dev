use std::string::String as Text;

use word_ports::Word;

pub struct Sentence {
    words: Vec<Word>,
    length: usize,
}

pub trait Measured {
    fn held(&self) -> Word;
    fn measured(&self) -> u32;
}

impl Sentence {
    pub fn aliased(self) -> Text {
        Text::default()
    }

    pub fn first(&self) -> Option<&Word> {
        self.words.first()
    }

    pub fn nested(&self, given: Vec<Option<bool>>) -> Word {
        given.first().map_or_default(|_given| Word::default())
    }
}

impl Measured for Sentence {
    fn held(&self) -> Word {
        Word::default()
    }

    fn measured(&self) -> u32 {
        self.length as u32
    }
}
