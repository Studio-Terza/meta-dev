use std::ops::Range;

use invariants::Ignoring;
use logos::Logos;
use pipeline::{Stepping, Walk};

use crate::Unlexed;

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    #[regex(r"[^\p{White_Space}]+", allow_greedy = true)]
    Word,
    #[regex(r"[^\p{White_Space}]*[.!]", priority = 6, allow_greedy = true)]
    Ending,
    #[regex(r"[^\p{White_Space}]*\?", priority = 6, allow_greedy = true)]
    Question,
    #[token("\n")]
    Break,
    #[regex(r"[\p{White_Space}&&[^\n]]+")]
    Space,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sentence {
    Open,
    Closed,
}

#[derive(Clone, Debug)]
struct Reading {
    words: usize,
    last: Option<Range<usize>>,
    asked: Option<Range<usize>>,
    sentence: Sentence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Short,
    Long,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prose<'text> {
    words: usize,
    answered: Option<&'text str>,
}

impl Reading {
    const UNREAD: Reading = Reading { words: 0, last: None, asked: None, sentence: Sentence::Closed };

    fn worded(self, span: Range<usize>, sentence: Sentence) -> Reading {
        let start = match self.sentence {
            Sentence::Open => self.last.as_ref().map_or(span.start, |open| open.start),
            Sentence::Closed => span.start,
        };
        Reading { words: self.words.saturating_add(1), last: Some(start..span.end), sentence, ..self }
    }
}

#[derive(Debug)]
struct Lexed {
    piece: Piece,
    span: Range<usize>,
}

impl Stepping for Reading {
    type Item = Lexed;

    fn stepped(self, Lexed { piece, span }: Lexed) -> Reading {
        match piece {
            Piece::Word => self.worded(span, Sentence::Open),
            Piece::Ending => self.worded(span, Sentence::Closed),
            Piece::Question => {
                let read = self.worded(span, Sentence::Closed);
                Reading { asked: read.last.clone(), ..read }
            }
            Piece::Break => Reading { sentence: Sentence::Closed, ..self },
            Piece::Space => self,
        }
    }
}

impl<'text> From<&'text str> for Prose<'text> {
    fn from(text: &'text str) -> Prose<'text> {
        let pieces = Piece::lexer(text)
            .spanned()
            .filter_map(|(lexed, span)| lexed.ignoring(Unlexed::NotThisGrammar).map(|piece| Lexed { piece, span }));
        let reading = Walk::stepped(Reading::UNREAD, pieces);
        let answered = reading.asked.or(reading.last).and_then(|span| text.get(span));
        Prose { words: reading.words, answered }
    }
}

impl<'text> Prose<'text> {
    #[must_use]
    pub fn length(&self, long: usize) -> Length {
        if self.words < long { Length::Short } else { Length::Long }
    }

    pub fn made<Held>(&self, built: impl FnOnce(&'text str) -> Held) -> Option<Held> {
        self.answered.map(built)
    }
}
