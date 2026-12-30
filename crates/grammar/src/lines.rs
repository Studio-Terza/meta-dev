use invariants::Ignoring;
use logos::{Lexer, Logos};

use crate::{Unlexed, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    #[regex("[^\n]+", allow_greedy = true)]
    Text,
    #[token("\n")]
    Break,
}

#[derive(Logos, Debug)]
enum Cell {
    #[regex("[^\t]+", |cell| cell.slice().to_owned(), allow_greedy = true)]
    Text(String),
    #[token("\t")]
    Tab,
}

#[derive(Debug)]
struct Broken<'text>(Lexer<'text, Piece>);

#[derive(Debug)]
pub struct Lines;

#[derive(Clone, Debug)]
struct Line {
    text: String,
    kept: String,
}

impl Piece {
    fn line(self, lexer: &mut Lexer<'_, Piece>) -> Line {
        match self {
            Piece::Break => Line { text: String::new(), kept: lexer.slice().to_owned() },
            Piece::Text => Piece::broken(lexer),
        }
    }

    fn broken(lexer: &mut Lexer<'_, Piece>) -> Line {
        let text = lexer.slice();
        let ending = lexer.next().map_or_default(|_break| lexer.slice());
        Line { text: text.to_owned(), kept: [text, ending].concat() }
    }
}

impl Iterator for Broken<'_> {
    type Item = Line;

    fn next(&mut self) -> Option<Line> {
        let piece = self.0.next()?.ignoring(Unlexed::NotThisGrammar).unwrap_or(Piece::Text);
        Some(piece.line(&mut self.0))
    }
}

impl Lines {
    #[must_use]
    pub fn of(text: &str) -> Vec<String> {
        Broken(Piece::lexer(text)).map(|line| line.text).collect()
    }

    #[must_use]
    pub fn kept(text: &str) -> Vec<String> {
        Broken(Piece::lexer(text)).map(|line| line.kept).collect()
    }

    #[must_use]
    pub fn fields(line: &str) -> Vec<String> {
        let cells = Whole::known(line).filter_map(|cell| match cell {
            Cell::Text(field) => Some(field),
            Cell::Tab => None,
        });
        cells.collect()
    }
}
