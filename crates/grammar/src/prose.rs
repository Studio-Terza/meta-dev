use file_ports::Text;
use invariants::Ignoring;
use logos::Logos;
use number_ports::Count;

use crate::Unlexed;

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Spaced {
    #[regex(r"[^\p{White_Space}]+", allow_greedy = true)]
    Word,
    #[regex(r"[\p{White_Space}]+")]
    Space,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
#[logos(subpattern word = r"[^\p{White_Space}]*[^\p{White_Space}.!?]")]
#[logos(subpattern space = r"[\p{White_Space}&&[^\n]]+")]
enum Sentence {
    #[regex(r"((?&word)(?&space))*(?&word)", |lexer| Text::from(lexer.slice()), allow_greedy = true)]
    #[regex(r"((?&word)(?&space))*[^\p{White_Space}]*[.!]", |lexer| Text::from(lexer.slice()), allow_greedy = true)]
    Told(Text),
    #[regex(r"((?&word)(?&space))*[^\p{White_Space}]*\?", |lexer| Text::from(lexer.slice()), allow_greedy = true)]
    Asked(Text),
    #[regex(r"[\p{White_Space}]+")]
    Space,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Short,
    Long,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prose {
    words: Count,
    answered: Option<Text>,
}

impl From<&Text> for Prose {
    fn from(text: &Text) -> Prose {
        let words = Spaced::lexer(text.as_ref()).filter(|spaced| *spaced == Ok(Spaced::Word));
        let said: Vec<Sentence> =
            Sentence::lexer(text.as_ref()).filter_map(|lexed| lexed.ignoring(Unlexed::NotThisGrammar)).collect();
        let asked = said.iter().rev().find_map(|sentence| match sentence {
            Sentence::Asked(asked) => Some(asked.clone()),
            Sentence::Told(_) | Sentence::Space => None,
        });
        let last = said.iter().rev().find_map(|sentence| match sentence {
            Sentence::Asked(last) | Sentence::Told(last) => Some(last.clone()),
            Sentence::Space => None,
        });
        Prose { words: Count::of(words), answered: asked.or(last) }
    }
}

impl Prose {
    #[must_use]
    pub fn length(&self, long: Count) -> Length {
        if self.words < long { Length::Short } else { Length::Long }
    }

    pub fn made<Held>(&self, built: impl FnOnce(&Text) -> Held) -> Option<Held> {
        self.answered.as_ref().map(built)
    }
}
