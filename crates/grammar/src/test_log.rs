use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unread, Whole};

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
    Failing { name: &'text str },
    Differed,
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
    type Unread = Unread;

    fn parsed(line: &'text str) -> Result<TestLine<'text>, Unread> {
        let ran = match Whole::tokens(line).unwrap_or_default().as_slice() {
            [Ran::Test, Ran::Word(name), Ran::Dots, Ran::Word("ok")] => Some(TestLine::ran(name, Verdict::Passed)),
            [Ran::Test, Ran::Word(name), Ran::Dots, Ran::Word("FAILED")] => Some(TestLine::ran(name, Verdict::Failed)),
            [Ran::Test, Ran::Word(name), Ran::Dots, Ran::Word("ignored" | "ignored,"), ..] => {
                Some(TestLine::ran(name, Verdict::Ignored))
            }
            [
                Ran::Word(TestLine::RULE),
                Ran::Space,
                Ran::Word(name),
                Ran::Space,
                Ran::Word(TestLine::STDOUT),
                Ran::Space,
                Ran::Word(TestLine::RULE),
            ] => Some(TestLine::Failing { name }),
            [Ran::Word(TestLine::DIFFERED)]
            | [Ran::Word(TestLine::ERROR), Ran::Space, Ran::Word(TestLine::DIFFERED)] => Some(TestLine::Differed),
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
        ran.or_else(running).ok_or(Unread)
    }
}

impl<'text> TestLine<'text> {
    pub const DIFFERED: &'static str = "golden-differs";
    const RULE: &'static str = "----";
    const STDOUT: &'static str = "stdout";
    const ERROR: &'static str = "Error:";

    fn ran(name: &'text str, verdict: Verdict) -> TestLine<'text> {
        TestLine::Ran { name, verdict }
    }
}
