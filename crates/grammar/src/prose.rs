use std::ops::Range;

use invariants::Ignoring;
use logos::Logos;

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
    ended: Vec<Range<usize>>,
    last: Option<Range<usize>>,
    asked: Option<Range<usize>>,
    sentence: Sentence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prose<'text> {
    text: &'text str,
    words: usize,
    answered: Option<&'text str>,
    sentences: Vec<Range<usize>>,
}

impl Reading {
    const UNREAD: Reading =
        Reading { words: 0, ended: Vec::new(), last: None, asked: None, sentence: Sentence::Closed };

    fn read(self, piece: Piece, span: Range<usize>) -> Reading {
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

    fn worded(self, span: Range<usize>, sentence: Sentence) -> Reading {
        let Reading { words, mut ended, last, asked, sentence: before } = self;
        let start = match (before, last) {
            (Sentence::Open, Some(open)) => open.start,
            (Sentence::Closed, Some(closed)) => {
                ended.push(closed);
                span.start
            }
            (Sentence::Open | Sentence::Closed, None) => span.start,
        };
        Reading { words: words.saturating_add(1), ended, last: Some(start..span.end), asked, sentence }
    }
}

impl<'text> From<&'text str> for Prose<'text> {
    fn from(text: &'text str) -> Prose<'text> {
        let reading = Piece::lexer(text)
            .spanned()
            .filter_map(|(lexed, span)| lexed.ignoring(Unlexed::NotThisGrammar).map(|piece| (piece, span)))
            .fold(Reading::UNREAD, |reading, (piece, span)| reading.read(piece, span));
        let answered = reading.asked.or_else(|| reading.last.clone()).and_then(|span| text.get(span));
        let sentences = reading.ended.into_iter().chain(reading.last).collect();
        Prose { text, words: reading.words, answered, sentences }
    }
}

impl<'text> Prose<'text> {
    #[must_use]
    pub fn words(&self) -> usize {
        self.words
    }

    #[must_use]
    pub fn answered(&self) -> Option<&'text str> {
        self.answered
    }

    #[must_use]
    pub fn sentences(&self) -> Vec<&'text str> {
        self.sentences.iter().filter_map(|span| self.text.get(span.clone())).collect()
    }

    #[must_use]
    pub fn between(&self, first: usize, last: usize) -> Option<&'text str> {
        let start = self.sentences.get(first)?.start;
        let end = self.sentences.get(last)?.end;
        self.text.get(start..end)
    }
}
