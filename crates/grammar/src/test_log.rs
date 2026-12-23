use file_ports::Text;
use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unlexed, Unread, Whole};

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Ran {
    #[token("test ")]
    Test,
    #[token(" ... ")]
    Dots,
    #[token(" ")]
    Space,
    #[regex("[^ ]+", |lexer| Text::from(lexer.slice()))]
    Word(Text),
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Running {
    #[regex(" *Running `")]
    Open,
    #[token("/")]
    Slash,
    #[token("`")]
    Close,
    #[regex("[^/` ]+", |lexer| Text::from(lexer.slice()))]
    Segment(Text),
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub enum TestLine {
    Running { package: Text, binary: Text },
    Ran { name: Text, verdict: Verdict },
    Failing { name: Text },
    Differed,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    #[strum(serialize = "ok")]
    Passed,
    #[strum(serialize = "FAILED")]
    Failed,
    #[strum(serialize = "ignored", serialize = "ignored,")]
    Ignored,
}

#[derive(strum::Display, strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phrase {
    #[strum(serialize = "golden-differs")]
    Differed,
    #[strum(serialize = "----")]
    Rule,
    #[strum(serialize = "stdout")]
    Stdout,
    #[strum(serialize = "Error:")]
    Error,
}

impl Ran {
    fn read(line: &Text) -> Option<TestLine> {
        let said = |word: &Text| word.as_ref().parse::<Phrase>().ignoring(Unlexed::NotThisGrammar);
        match Whole::tokens(line)?.as_slice() {
            [Ran::Test, Ran::Word(name), Ran::Dots, Ran::Word(ended), rest @ ..] => {
                let verdict = ended.as_ref().parse::<Verdict>().ignoring(Unlexed::NotThisGrammar)?;
                let whole = rest.is_empty() || verdict == Verdict::Ignored;
                whole.then(|| TestLine::Ran { name: name.clone(), verdict })
            }
            [
                Ran::Word(opened),
                Ran::Space,
                Ran::Word(name),
                Ran::Space,
                Ran::Word(stream),
                Ran::Space,
                Ran::Word(closed),
            ] => {
                let ruled =
                    [opened, stream, closed].map(said) == [Phrase::Rule, Phrase::Stdout, Phrase::Rule].map(Some);
                ruled.then(|| TestLine::Failing { name: name.clone() })
            }
            [Ran::Word(errored), Ran::Space, Ran::Word(differed)] => {
                let marked = [errored, differed].map(said) == [Phrase::Error, Phrase::Differed].map(Some);
                marked.then_some(TestLine::Differed)
            }
            [Ran::Word(differed)] => (said(differed)? == Phrase::Differed).then_some(TestLine::Differed),
            [..] => None,
        }
    }
}

impl Running {
    fn read(line: &Text) -> Option<TestLine> {
        let tokens = Whole::tokens(line)?;
        let [Running::Open, path @ .., Running::Close] = tokens.as_slice() else { return None };
        let segments: Vec<&str> = path
            .iter()
            .filter_map(|token| match token {
                Running::Segment(segment) => Some(segment.as_ref()),
                Running::Open | Running::Slash | Running::Close => None,
            })
            .collect();
        let [.., "build", package, hash, "out", file] = segments.as_slice() else { return None };
        let binary = file.get(..file.len().checked_sub("-0123456789abcdef".len())?)?;
        let hashed = *file == format!("{binary}-{hash}");
        hashed.then(|| TestLine::Running { package: Text::from(*package), binary: Text::from(binary) })
    }
}

impl Grammar for TestLine {
    type Unread = Unread;

    fn parsed(line: &Text) -> Result<TestLine, Unread> {
        Ran::read(line).or_else(|| Running::read(line)).ok_or(Unread)
    }
}
