use logos::Logos;

use crate::Whole;

pub(super) trait Spelled<'text>: Logos<'text, Source = str, Extras = ()> {
    fn of(text: &'text str) -> Option<Self> {
        Whole::lexed(text)?.only()
    }
}

impl<'text, Token: Logos<'text, Source = str, Extras = ()>> Spelled<'text> for Token {}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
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
    #[regex(r"([^/\x00]*/)*rm")]
    Rm,
    #[regex(r"([^/\x00]*/)*rmdir")]
    Rmdir,
    #[regex(r"([^/\x00]*/)*cargo")]
    Cargo,
    #[regex(r"([^/\x00]*/)*git")]
    Git,
    #[regex(r"([^/\x00]*/)*(bash|sh|zsh|dash|ksh)")]
    Shell,
    #[regex(r"([^/\x00]*/)*xargs")]
    Xargs,
    #[regex(r"([^/\x00]*/)*find")]
    Find,
    #[regex(r"([^/\x00]*/)*(sed|gsed)")]
    Sed,
    #[regex(r"([^/\x00]*/)*tee")]
    Tee,
    #[regex(r"([^/\x00]*/)*mv")]
    Mv,
    #[regex(r"([^/\x00]*/)*gh")]
    Gh,
    #[token("cd")]
    #[token("pushd")]
    Cd,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Listing {
    #[token("for")]
    #[token("select")]
    #[token("case")]
    Listed,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SedFlag {
    #[regex(r"-[A-Za-z]*i[^\x00]*|--in-place[^\x00]*", allow_greedy = true)]
    InPlace,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dashed {
    #[regex(r"-[^\x00]*", allow_greedy = true)]
    Flag,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Argued {
    #[token("-exec")]
    #[token("-execdir")]
    #[token("-ok")]
    #[token("-okdir")]
    Exec,
    #[token("-delete")]
    Delete,
    #[token(";")]
    #[token("+")]
    Terminator,
    #[token("clean")]
    Clean,
    #[token("-I")]
    #[token("-J")]
    #[token("-L")]
    #[token("-n")]
    #[token("-P")]
    #[token("-s")]
    #[token("-E")]
    #[token("-d")]
    #[token("-a")]
    #[token("-R")]
    #[token("-S")]
    Valued,
    #[regex(r"-[A-Za-z]*c[A-Za-z]*", priority = 3)]
    Script,
    #[regex(r"[-+][^\x00]*", priority = 1, allow_greedy = true)]
    Flag,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Merging {
    #[token("pr")]
    Pr,
    #[token("merge")]
    Merge,
    #[token("-A")]
    #[token("-b")]
    #[token("-F")]
    #[token("-t")]
    #[token("--author-email")]
    #[token("--body")]
    #[token("--body-file")]
    #[token("--subject")]
    #[token("--match-head-commit")]
    Valued,
    #[token("-R")]
    #[token("--repo")]
    Repository,
    #[regex(r"-[^\x00]*", priority = 1, allow_greedy = true)]
    Flag,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Joined<'text> {
    #[regex(r"(?s)--repo=.*", |lexer| lexer.slice().get("--repo=".len()..), allow_greedy = true)]
    Repository(&'text str),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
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
