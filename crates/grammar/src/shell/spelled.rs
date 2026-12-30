use logos::Logos;

use crate::Whole;

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spelling {
    #[token("for")]
    #[token("select")]
    #[token("while")]
    #[token("until")]
    #[token("if")]
    #[token("then")]
    #[token("elif")]
    #[token("else")]
    #[token("fi")]
    #[token("do")]
    #[token("done")]
    #[token("case")]
    #[token("esac")]
    #[token("function")]
    #[token("coproc")]
    #[token("time")]
    #[token("!")]
    #[token("{")]
    #[token("}")]
    #[token("[[")]
    #[token("]]")]
    Keyword,
    #[regex(r"[A-Za-z_][A-Za-z0-9_]*\+?=[^\x00]*", priority = 100, allow_greedy = true)]
    Assignment,
    #[token("export")]
    Export,
    #[regex(r"([^/\x00]*/)*git")]
    Git,
    #[token("cd")]
    #[token("pushd")]
    Cd,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Listing {
    #[token("for")]
    #[token("select")]
    #[token("case")]
    Listed,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dashed {
    #[regex(r"-[^\x00]*", allow_greedy = true)]
    Flag,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gitting {
    #[token("push")]
    Push,
    #[token("-C")]
    Directed,
    #[token("-c")]
    #[token("--git-dir")]
    #[token("--work-tree")]
    #[token("--namespace")]
    Valued,
    #[regex(r"-[^\x00]*", priority = 1, allow_greedy = true)]
    Flag,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Speaking {
    #[token("-C")]
    #[token("-c")]
    #[token("--git-dir")]
    #[token("--work-tree")]
    #[token("-R")]
    #[token("--repo")]
    #[token("--workspace")]
    #[token("--harness")]
    Valued,
    #[regex(r"-[^\x00]*", priority = 1, allow_greedy = true)]
    Flag,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Branching {
    #[token("worktree")]
    Worktree,
    #[token("add")]
    Add,
    #[token("switch")]
    #[token("checkout")]
    Switch,
    #[token("-b")]
    #[token("-B")]
    #[token("-c")]
    #[token("-C")]
    Named,
    #[token("--reason")]
    Valued,
    #[regex(r"-[^\x00]*", priority = 1, allow_greedy = true)]
    Flag,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pathed<'text> {
    #[regex(r"[^/\x00]*/")]
    Directory,
    #[regex(r"[^/\x00]+", |lexer| lexer.slice())]
    Base(&'text str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Skip {
    Valued,
    Flag,
}

pub(super) trait Skipping {
    fn skip(text: &str) -> Option<Skip>;
}

impl Skipping for Speaking {
    fn skip(text: &str) -> Option<Skip> {
        match Speaking::of(text)? {
            Speaking::Valued => Some(Skip::Valued),
            Speaking::Flag => Some(Skip::Flag),
        }
    }
}

impl Skipping for Branching {
    fn skip(text: &str) -> Option<Skip> {
        match Branching::of(text) {
            Some(Branching::Named | Branching::Valued) => Some(Skip::Valued),
            Some(Branching::Flag) => Some(Skip::Flag),
            Some(Branching::Worktree | Branching::Add | Branching::Switch) | None => None,
        }
    }
}
