use derive::Foreign;
use logos::Logos;

use crate::{Grammar, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    #[token("::notice::")]
    Notice,
    #[token("::warning::")]
    Warning,
    #[token("::error::")]
    Error,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Escaped<'text> {
    #[token("%25")]
    Percent,
    #[token("%0D")]
    Return,
    #[token("%0A")]
    Feed,
    #[regex("[^%\n]+", |lexer| lexer.slice())]
    Run(&'text str),
    #[token("\n")]
    Ended,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Named<'text> {
    #[regex("[A-Za-z_][A-Za-z0-9_-]*=", |lexer| lexer.slice().get(..lexer.slice().len().saturating_sub(1)))]
    Name(&'text str),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Valued<'text> {
    #[regex("[^\n]*\n", |lexer| lexer.slice().get(..lexer.slice().len().saturating_sub(1)), allow_greedy = true)]
    Value(&'text str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Notice,
    Warning,
    Error,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Annotated {
    pub severity: Severity,
    pub message: String,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assignment<'text> {
    pub name: &'text str,
    pub value: &'text str,
}

impl Grammar<'_> for Annotated {
    fn read(text: &str) -> Option<Annotated> {
        let prefixed = Whole::prefixed::<Command>(text)?;
        let severity = match prefixed.token {
            Command::Notice => Severity::Notice,
            Command::Warning => Severity::Warning,
            Command::Error => Severity::Error,
        };
        let pieces: Vec<Escaped<'_>> = Whole::tokens(prefixed.rest)?;
        let body = match pieces.split_last() {
            Some((Escaped::Ended, body)) => Some(body),
            Some((Escaped::Percent | Escaped::Return | Escaped::Feed | Escaped::Run(_), _)) | None => None,
        }?;
        let message = body
            .iter()
            .map(|piece| match piece {
                Escaped::Percent => Some("%"),
                Escaped::Return => Some("\r"),
                Escaped::Feed => Some("\n"),
                Escaped::Run(run) => Some(*run),
                Escaped::Ended => None,
            })
            .collect::<Option<String>>()?;
        Some(Annotated { severity, message })
    }
}

impl<'text> Grammar<'text> for Assignment<'text> {
    fn read(text: &'text str) -> Option<Assignment<'text>> {
        let prefixed = Whole::prefixed::<Named<'text>>(text)?;
        let Named::Name(name) = prefixed.token;
        let [Valued::Value(value)]: [Valued<'text>; 1] = Whole::exactly(prefixed.rest)?;
        Some(Assignment { name, value })
    }
}
