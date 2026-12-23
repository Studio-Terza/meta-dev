use std::str::FromStr;

use invariants::Ignoring;
use logos::Logos;

use super::Interpreter;
use crate::{Unlexed, Whole};

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spelling {
    #[strum(
        serialize = "for",
        serialize = "select",
        serialize = "while",
        serialize = "until",
        serialize = "if",
        serialize = "then",
        serialize = "elif",
        serialize = "else",
        serialize = "fi",
        serialize = "do",
        serialize = "done",
        serialize = "case",
        serialize = "esac",
        serialize = "function",
        serialize = "coproc",
        serialize = "time",
        serialize = "!",
        serialize = "{",
        serialize = "}",
        serialize = "[[",
        serialize = "]]"
    )]
    Keyword,
    #[strum(disabled)]
    Assignment,
    #[strum(serialize = "export")]
    Export,
    #[strum(serialize = "rm")]
    Rm,
    #[strum(serialize = "rmdir")]
    Rmdir,
    #[strum(serialize = "cargo")]
    Cargo,
    #[strum(serialize = "git")]
    Git,
    #[strum(serialize = "bash", serialize = "sh", serialize = "zsh", serialize = "dash", serialize = "ksh")]
    Shell,
    #[strum(serialize = "xargs")]
    Xargs,
    #[strum(serialize = "find")]
    Find,
    #[strum(serialize = "sed", serialize = "gsed")]
    Sed,
    #[strum(serialize = "tee")]
    Tee,
    #[strum(serialize = "mv")]
    Mv,
    #[strum(serialize = "gh")]
    Gh,
    #[strum(serialize = "cd", serialize = "pushd")]
    Cd,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Listing {
    #[strum(serialize = "for", serialize = "select", serialize = "case")]
    Listed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SedFlag {
    InPlace,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Flag;

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Argued {
    #[strum(serialize = "-exec", serialize = "-execdir", serialize = "-ok", serialize = "-okdir")]
    Exec,
    #[strum(serialize = "-delete")]
    Delete,
    #[strum(serialize = ";", serialize = "+")]
    Terminator,
    #[strum(serialize = "clean")]
    Clean,
    #[strum(
        serialize = "-I",
        serialize = "-J",
        serialize = "-L",
        serialize = "-n",
        serialize = "-P",
        serialize = "-s",
        serialize = "-E",
        serialize = "-d",
        serialize = "-a",
        serialize = "-R",
        serialize = "-S"
    )]
    Valued,
    #[strum(disabled)]
    Script,
    #[strum(disabled)]
    Flag,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Merging {
    #[strum(serialize = "pr")]
    Pr,
    #[strum(serialize = "merge")]
    Merge,
    #[strum(
        serialize = "-A",
        serialize = "-b",
        serialize = "-F",
        serialize = "-t",
        serialize = "--author-email",
        serialize = "--body",
        serialize = "--body-file",
        serialize = "--subject",
        serialize = "--match-head-commit"
    )]
    Valued,
    #[strum(serialize = "-R", serialize = "--repo")]
    Repository,
    #[strum(disabled)]
    Flag,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Joined {
    #[token("--repo=")]
    Repository,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gitting {
    #[strum(serialize = "push")]
    Push,
    #[strum(serialize = "-C")]
    Directed,
    #[strum(serialize = "-c", serialize = "--git-dir", serialize = "--work-tree", serialize = "--namespace")]
    Valued,
    #[strum(disabled)]
    Flag,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Speaking {
    #[strum(
        serialize = "-C",
        serialize = "-c",
        serialize = "--git-dir",
        serialize = "--work-tree",
        serialize = "-R",
        serialize = "--repo",
        serialize = "--workspace",
        serialize = "--harness"
    )]
    Valued,
    #[strum(disabled)]
    Flag,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Branching {
    #[strum(serialize = "worktree")]
    Worktree,
    #[strum(serialize = "add")]
    Add,
    #[strum(serialize = "switch", serialize = "checkout")]
    Switch,
    #[strum(serialize = "-b", serialize = "-B", serialize = "-c", serialize = "-C")]
    Named,
    #[strum(serialize = "--reason")]
    Valued,
    #[strum(disabled)]
    Flag,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Assigned {
    #[regex(r"[A-Za-z_][A-Za-z0-9_]*\+?=[^\x00]*", allow_greedy = true)]
    Assignment,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pathed<'text> {
    #[regex(r"[^/\x00]*/")]
    Directory,
    #[regex(r"[^/\x00]+", |lexer| lexer.slice())]
    Base(&'text str),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum SedInPlace {
    #[regex(r"-[A-Za-z]*i[^\x00]*|--in-place[^\x00]*", allow_greedy = true)]
    InPlace,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Dashed {
    #[regex(r"-[^\x00]*", allow_greedy = true)]
    Flag,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Signed {
    #[regex(r"[-+][^\x00]*", allow_greedy = true)]
    Flag,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Scripted {
    #[regex(r"-[A-Za-z]*c[A-Za-z]*")]
    Script,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Home {
    File,
    Shell,
}

#[derive(Debug)]
struct Written;

impl Written {
    const NUL: char = '\0';

    fn spelled<Spelled: FromStr>(text: &str) -> Option<Spelled> {
        Some(text)
            .filter(|word| !word.contains(Written::NUL))
            .and_then(|word| Spelled::from_str(word).ignoring(Unlexed::NotThisGrammar))
    }
}

impl<'text> Pathed<'text> {
    pub(super) fn last(text: &'text str) -> Option<Pathed<'text>> {
        let pieces: Vec<Pathed<'text>> = Whole::tokens(text)?;
        match pieces.as_slice() {
            [Pathed::Directory, .., last] => Some(*last),
            [..] => None,
        }
    }

    fn spelled<Spelled: FromStr>(text: &'text str) -> Option<Spelled> {
        match Pathed::last(text)? {
            Pathed::Base(base) => Written::spelled(base),
            Pathed::Directory => None,
        }
    }
}

impl Spelling {
    pub(super) fn of(text: &str) -> Option<Spelling> {
        let assigned = Whole::exactly(text).map(|[Assigned::Assignment]: [Assigned; 1]| Spelling::Assignment);
        let filed = || Pathed::spelled(text).filter(|spelled: &Spelling| spelled.home() == Home::File);
        assigned.or_else(|| Written::spelled(text)).or_else(filed)
    }

    fn home(self) -> Home {
        match self {
            Spelling::Rm
            | Spelling::Rmdir
            | Spelling::Cargo
            | Spelling::Git
            | Spelling::Shell
            | Spelling::Xargs
            | Spelling::Find
            | Spelling::Sed
            | Spelling::Tee
            | Spelling::Mv
            | Spelling::Gh => Home::File,
            Spelling::Keyword | Spelling::Assignment | Spelling::Export | Spelling::Cd => Home::Shell,
        }
    }
}

impl Listing {
    pub(super) fn of(text: &str) -> Option<Listing> {
        Written::spelled(text)
    }
}

impl SedFlag {
    pub(super) fn of(text: &str) -> Option<SedFlag> {
        let in_place = Whole::exactly(text).map(|[SedInPlace::InPlace]: [SedInPlace; 1]| SedFlag::InPlace);
        in_place.or_else(|| Whole::exactly(text).map(|[Dashed::Flag]: [Dashed; 1]| SedFlag::Other))
    }
}

impl Flag {
    pub(super) fn of(text: &str) -> Option<Flag> {
        Whole::exactly(text).map(|[Dashed::Flag]: [Dashed; 1]| Flag)
    }
}

impl Interpreter {
    pub(super) fn of(text: &str) -> Option<Interpreter> {
        Written::spelled(text).or_else(|| Pathed::spelled(text))
    }
}

impl Argued {
    pub(super) fn of(text: &str) -> Option<Argued> {
        let spelled = Written::spelled(text);
        spelled
            .or_else(|| Whole::exactly(text).map(|[Scripted::Script]: [Scripted; 1]| Argued::Script))
            .or_else(|| Whole::exactly(text).map(|[Signed::Flag]: [Signed; 1]| Argued::Flag))
    }
}

pub(super) trait Flagged: FromStr {
    const FLAG: Self;

    fn of(text: &str) -> Option<Self> {
        let spelled = Written::spelled(text);
        spelled.or_else(|| Whole::exactly(text).map(|[Dashed::Flag]: [Dashed; 1]| Self::FLAG))
    }
}

impl Flagged for Merging {
    const FLAG: Merging = Merging::Flag;
}

impl Flagged for Gitting {
    const FLAG: Gitting = Gitting::Flag;
}

impl Flagged for Branching {
    const FLAG: Branching = Branching::Flag;
}

impl Flagged for Speaking {
    const FLAG: Speaking = Speaking::Flag;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Skip {
    Valued,
    Flag,
}

pub(super) trait Skipping {
    fn skip(text: &str) -> Option<Skip>;
}

impl Skipping for Merging {
    fn skip(text: &str) -> Option<Skip> {
        match Merging::of(text) {
            Some(Merging::Valued | Merging::Repository) => Some(Skip::Valued),
            Some(Merging::Flag) => Some(Skip::Flag),
            Some(Merging::Pr | Merging::Merge) | None => None,
        }
    }
}

impl Skipping for Argued {
    fn skip(text: &str) -> Option<Skip> {
        match Argued::of(text)? {
            Argued::Valued => Some(Skip::Valued),
            Argued::Flag | Argued::Script | Argued::Exec | Argued::Delete => Some(Skip::Flag),
            Argued::Terminator | Argued::Clean => None,
        }
    }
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
