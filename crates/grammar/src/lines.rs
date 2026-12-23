use std::vec::IntoIter;

use file_ports::Text;
use invariants::Ignoring;
use logos::{Lexer, Logos};

use crate::Unlexed;

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    #[regex("[^\n]+", allow_greedy = true)]
    Text,
    #[token("\n")]
    Break,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Cell {
    #[regex("[^\t]+", |lexer| Text::from(lexer.slice()), allow_greedy = true)]
    Text(Text),
    #[token("\t")]
    Tab,
}

#[derive(Debug)]
struct Broken<'text>(Lexer<'text, Piece>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fields(Vec<Text>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines(Vec<Text>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptLines(Vec<Text>);

#[derive(Clone, Debug)]
struct Line {
    text: Text,
    kept: Text,
}

impl Iterator for Broken<'_> {
    type Item = Line;

    fn next(&mut self) -> Option<Line> {
        let Broken(lexer) = self;
        let piece = lexer.next()?.ignoring(Unlexed::NotThisGrammar).unwrap_or(Piece::Text);
        let slice = lexer.slice();
        Some(match piece {
            Piece::Break => Line { text: Text::default(), kept: Text::from(slice) },
            Piece::Text => {
                let ending = lexer.next().map_or_default(|_break| lexer.slice());
                Line { text: Text::from(slice), kept: Text::new([slice, ending].concat()) }
            }
        })
    }
}

impl From<&Text> for Lines {
    fn from(text: &Text) -> Lines {
        Lines(Broken(Piece::lexer(text.as_ref())).map(|line| line.text).collect())
    }
}

impl From<&Text> for KeptLines {
    fn from(text: &Text) -> KeptLines {
        KeptLines(Broken(Piece::lexer(text.as_ref())).map(|line| line.kept).collect())
    }
}

impl From<&Text> for Fields {
    fn from(text: &Text) -> Fields {
        let cells = Cell::lexer(text.as_ref()).filter_map(|cell| cell.ignoring(Unlexed::NotThisGrammar));
        Fields(
            cells
                .filter_map(|cell| match cell {
                    Cell::Text(held) => Some(held),
                    Cell::Tab => None,
                })
                .collect(),
        )
    }
}

impl AsRef<[Text]> for Fields {
    fn as_ref(&self) -> &[Text] {
        &self.0
    }
}

impl IntoIterator for Lines {
    type Item = Text;
    type IntoIter = IntoIter<Text>;

    fn into_iter(self) -> IntoIter<Text> {
        self.0.into_iter()
    }
}

impl IntoIterator for KeptLines {
    type Item = Text;
    type IntoIter = IntoIter<Text>;

    fn into_iter(self) -> IntoIter<Text> {
        self.0.into_iter()
    }
}
