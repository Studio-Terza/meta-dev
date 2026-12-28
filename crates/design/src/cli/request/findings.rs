use std::num::NonZeroU32;

use grammar::Whole;
use json_derive::Ours;
use logos::Logos;
use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Deserialize, Display, Newtype, Serialize};

use super::cited::{Detail, MessageRef};

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Findings {
    verdict: Verdict,
    #[serde(rename = "finding", default, skip_serializing_if = "Vec::is_empty")]
    found: Vec<Finding>,
}

#[derive(serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Verdict {
    Done,
    Flagged,
    Again,
    Stuck,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(try_from = "Spelled")]
pub(crate) struct Finding {
    kind: Kind,
    at: Vec<Site>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    count: Option<Tally>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    commit: Option<Commit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    said: Option<MessageRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    detail: Option<Detail>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Spelled {
    kind: Kind,
    at: Vec<Site>,
    #[serde(default)]
    count: Option<Tally>,
    #[serde(default)]
    commit: Option<Commit>,
    #[serde(default)]
    said: Option<MessageRef>,
    #[serde(default)]
    detail: Option<Detail>,
}

#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("a finding names at least one site in the workspace")]
pub(crate) struct Siteless;

#[derive(serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kind {
    Wrong,
    Unsound,
    Exception,
    Prose,
    Duplicate,
    Dead,
    Survivor,
    Untested,
    Slow,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(try_from = "Spanned")]
pub(crate) struct Site {
    path: WorkPath,
    from: LineNumber,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to: Option<LineNumber>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Spanned {
    path: WorkPath,
    from: LineNumber,
    #[serde(default)]
    to: Option<LineNumber>,
}

#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("a site's line range ends at or after it begins")]
pub(crate) struct Unspanned;

#[derive(Newtype, CheckedDeserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub(crate) struct WorkPath(String);

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(subpattern step = "[A-Za-z0-9._-]*[A-Za-z0-9_-][A-Za-z0-9._-]*")]
enum Stepped {
    #[regex("(?&step)(/(?&step))*")]
    Steps,
}

#[derive(Debug, thiserror::Error)]
#[error(
    "a path is relative to the workspace, in letters, digits, dots, dashes, underscores and single slashes, and \
     climbs out of no directory"
)]
pub(crate) struct Unpathed;

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LineNumber(NonZeroU32);

#[derive(Newtype, CheckedDeserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub(crate) struct Commit(String);

#[derive(Debug, thiserror::Error)]
#[error("a commit is forty hexadecimal digits")]
pub(crate) struct Unhashed;

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tally(u32);

impl TryFrom<Spelled> for Finding {
    type Error = Siteless;

    fn try_from(spelled: Spelled) -> Result<Finding, Siteless> {
        let Spelled { kind, at, count, commit, said, detail } = spelled;
        let sited = !at.is_empty();
        sited.then_some(Finding { kind, at, count, commit, said, detail }).ok_or(Siteless)
    }
}

impl TryFrom<Spanned> for Site {
    type Error = Unspanned;

    fn try_from(spanned: Spanned) -> Result<Site, Unspanned> {
        let Spanned { path, from, to } = spanned;
        let spans = to.is_none_or(|last| last >= from);
        spans.then_some(Site { path, from, to }).ok_or(Unspanned)
    }
}

impl Checked for WorkPath {
    type Error = Unpathed;

    fn checked(text: &String) -> Result<&String, Unpathed> {
        Whole::exactly(text).map(|[Stepped::Steps]| text).ok_or(Unpathed)
    }
}

impl Commit {
    const DIGITS: usize = 40;
}

impl Checked for Commit {
    type Error = Unhashed;

    fn checked(text: &String) -> Result<&String, Unhashed> {
        let hexadecimal = text.chars().all(|letter| letter.is_ascii_hexdigit());
        (hexadecimal && text.len() == Commit::DIGITS).then_some(text).ok_or(Unhashed)
    }
}
