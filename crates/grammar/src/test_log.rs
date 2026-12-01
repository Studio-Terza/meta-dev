use derive::Foreign;
use logos::Logos;

use crate::{Grammar, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Ran<'text> {
    #[token("test ")]
    Test,
    #[token(" ... ")]
    Dots,
    #[token(" ")]
    Space,
    #[regex("[^ ]+", |lexer| lexer.slice())]
    Word(&'text str),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Running<'text> {
    #[regex(" *Running `")]
    Open,
    #[token("/")]
    Slash,
    #[token("`")]
    Close,
    #[regex("[^/` ]+", |lexer| lexer.slice())]
    Segment(&'text str),
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestLine<'text> {
    Running { package: &'text str, binary: &'text str },
    Ran { name: &'text str, verdict: Verdict },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Passed,
    Failed,
    Ignored,
}

impl<'text> Running<'text> {
    const HASH: usize = "-0123456789abcdef".len();

    fn segment(&self) -> Option<&'text str> {
        match *self {
            Running::Segment(segment) => Some(segment),
            Running::Open | Running::Slash | Running::Close => None,
        }
    }

    fn binary(file: &'text str, hash: &str) -> Option<&'text str> {
        let binary = file.get(..file.len().checked_sub(Running::HASH)?)?;
        let suffix = file.get(binary.len()..)?;
        (suffix == ["-", hash].concat()).then_some(binary)
    }
}

impl<'text> Grammar<'text> for TestLine<'text> {
    fn read(line: &'text str) -> Option<TestLine<'text>> {
        let ran = match Whole::tokens(line).unwrap_or_default().as_slice() {
            [Ran::Test, Ran::Word(name), Ran::Dots, Ran::Word("ok")] => Some((*name, Verdict::Passed)),
            [Ran::Test, Ran::Word(name), Ran::Dots, Ran::Word("FAILED")] => Some((*name, Verdict::Failed)),
            [Ran::Test, Ran::Word(name), Ran::Dots, Ran::Word("ignored" | "ignored,"), ..] => {
                Some((*name, Verdict::Ignored))
            }
            _ => None,
        };
        let running = || {
            let segments: Vec<&'text str> = match Whole::tokens(line)?.as_slice() {
                [Running::Open, path @ .., Running::Close] => path.iter().filter_map(Running::segment).collect(),
                _ => Vec::new(),
            };
            match segments.as_slice() {
                [.., "build", package, hash, "out", file] => {
                    Running::binary(file, hash).map(|binary| TestLine::Running { package, binary })
                }
                _ => None,
            }
        };
        ran.map(|(name, verdict)| TestLine::Ran { name, verdict }).or_else(running)
    }
}
