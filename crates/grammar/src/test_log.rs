use std::str::FromStr;

use file_ports::Text;
use golden::Marker;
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

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
enum Phrase {
    #[strum(serialize = "----")]
    Rule,
    #[strum(serialize = "stdout")]
    Stdout,
    #[strum(serialize = "Error:")]
    Error,
    #[strum(serialize = "build")]
    Build,
    #[strum(serialize = "out")]
    Out,
}

#[derive(derive_more::Display, Debug)]
#[display("{binary}-{hash}")]
struct Hashed<'log> {
    binary: &'log Text,
    hash: &'log Text,
}

impl Ran {
    fn read(line: &Text) -> Option<TestLine> {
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
                let ruled = [opened, stream, closed].map(Phrase::said)
                    == [Phrase::Rule, Phrase::Stdout, Phrase::Rule].map(Some);
                ruled.then(|| TestLine::Failing { name: name.clone() })
            }
            [Ran::Word(errored), Ran::Space, Ran::Word(differed)] => {
                let opened = Phrase::said(errored).filter(|phrase| *phrase == Phrase::Error);
                opened.zip(Phrase::said(differed)).map(|(_error, marker): (Phrase, Marker)| TestLine::from(marker))
            }
            [Ran::Word(differed)] => Phrase::said(differed).map(|marker: Marker| TestLine::from(marker)),
            [..] => None,
        }
    }
}

impl Running {
    fn read(line: &Text) -> Option<TestLine> {
        let tokens = Whole::tokens(line)?;
        let [Running::Open, path @ .., Running::Close] = tokens.as_slice() else { return None };
        let segments: Vec<&Text> = path
            .iter()
            .filter_map(|token| match token {
                Running::Segment(segment) => Some(segment),
                Running::Open | Running::Slash | Running::Close => None,
            })
            .collect();
        let [.., build, package, hash, out, file] = segments.as_slice() else { return None };
        let placed = [build, out].map(|folder| Phrase::said(folder)) == [Phrase::Build, Phrase::Out].map(Some);
        let hashed = Hashed { binary: &Text::default(), hash }.to_string();
        let kept = file.as_ref().len().checked_sub(hashed.len()).and_then(|end| file.as_ref().get(..end))?;
        let binary = Text::from(kept);
        let whole = Text::told(&Hashed { binary: &binary, hash }) == **file;
        (placed && whole).then(|| TestLine::Running { package: Text::clone(package), binary })
    }
}

impl Phrase {
    fn said<Word: FromStr>(word: &Text) -> Option<Word> {
        word.as_ref().parse::<Word>().ignoring(Unlexed::NotThisGrammar)
    }
}

impl From<Marker> for TestLine {
    fn from(Marker::Differed: Marker) -> TestLine {
        TestLine::Differed
    }
}

impl Grammar for TestLine {
    type Unread = Unread;

    fn parsed(line: &Text) -> Result<TestLine, Unread> {
        Ran::read(line).or_else(|| Running::read(line)).ok_or(Unread)
    }
}
