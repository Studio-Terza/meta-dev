use std::str::FromStr;

use invariants::Ignoring;
use logos::Logos;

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
    #[strum(serialize = "perl")]
    Perl,
    #[strum(serialize = "tee")]
    Tee,
    #[strum(serialize = "mv")]
    Mv,
    #[strum(serialize = "gh")]
    Gh,
    #[strum(serialize = "cd", serialize = "pushd")]
    Cd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SedFlag {
    InPlace,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PerlFlag {
    InPlace,
    Other,
}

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
        serialize = "-R",
        serialize = "--author-email",
        serialize = "--body",
        serialize = "--body-file",
        serialize = "--subject",
        serialize = "--repo",
        serialize = "--match-head-commit"
    )]
    Valued,
    #[strum(disabled)]
    Flag,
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

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Assigned {
    #[regex(r"[A-Za-z_][A-Za-z0-9_]*\+?=[^\x00]*", allow_greedy = true)]
    Assignment,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Pathed<'text> {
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
enum PerlInPlace {
    #[regex(r"-[a-hj-z]*i[^\x00]*", allow_greedy = true)]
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

impl Spelling {
    pub(super) fn of(text: &str) -> Option<Spelling> {
        let assigned = Whole::exactly(text).map(|[Assigned::Assignment]: [Assigned; 1]| Spelling::Assignment);
        assigned.or_else(|| Written::spelled(text)).or_else(|| {
            let pieces: Vec<Pathed<'_>> = Whole::tokens(text)?;
            match pieces.as_slice() {
                [Pathed::Directory, .., Pathed::Base(base)] => {
                    Written::spelled::<Spelling>(base).and_then(Spelling::command)
                }
                [..] => None,
            }
        })
    }

    fn command(self) -> Option<Spelling> {
        match self {
            Spelling::Rm
            | Spelling::Rmdir
            | Spelling::Cargo
            | Spelling::Git
            | Spelling::Shell
            | Spelling::Xargs
            | Spelling::Find
            | Spelling::Sed
            | Spelling::Perl
            | Spelling::Tee
            | Spelling::Mv
            | Spelling::Gh => Some(self),
            Spelling::Keyword | Spelling::Assignment | Spelling::Export | Spelling::Cd => None,
        }
    }
}

impl SedFlag {
    pub(super) fn of(text: &str) -> Option<SedFlag> {
        let in_place = Whole::exactly(text).map(|[SedInPlace::InPlace]: [SedInPlace; 1]| SedFlag::InPlace);
        in_place.or_else(|| Whole::exactly(text).map(|[Dashed::Flag]: [Dashed; 1]| SedFlag::Other))
    }
}

impl PerlFlag {
    pub(super) fn of(text: &str) -> Option<PerlFlag> {
        let in_place = Whole::exactly(text).map(|[PerlInPlace::InPlace]: [PerlInPlace; 1]| PerlFlag::InPlace);
        in_place.or_else(|| Whole::exactly(text).map(|[Dashed::Flag]: [Dashed; 1]| PerlFlag::Other))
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

impl Merging {
    pub(super) fn of(text: &str) -> Option<Merging> {
        let spelled = Written::spelled(text);
        spelled.or_else(|| Whole::exactly(text).map(|[Dashed::Flag]: [Dashed; 1]| Merging::Flag))
    }
}

impl Gitting {
    pub(super) fn of(text: &str) -> Option<Gitting> {
        let spelled = Written::spelled(text);
        spelled.or_else(|| Whole::exactly(text).map(|[Dashed::Flag]: [Dashed; 1]| Gitting::Flag))
    }
}
