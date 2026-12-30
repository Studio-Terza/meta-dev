use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Not;
use std::str::FromStr;

use grammar::{Unread, Whole};
use json_derive::{Ours, Shaped};
use json_ports::Text;
use logos::Logos;
use newtype::Count;
use newtype_derive::{Deserialize, Display, Parsed, Serialize};
use pipeline::{Stepping, Walk};
use port_derive::Op;
use store_derive::{Columns, Statement};
use store_ports::{Fetches, Query, Statement, StoreFailure};
use transcript_ports::{Authorship, Body, Instant, SessionId, Stop, Uuid};

use crate::day::Dated;

#[derive(Clone, Copy, Debug, Op)]
pub struct OwnerHistory;

#[derive(Clone, Debug, Op)]
pub struct LastSaid(SessionId);

#[derive(Debug, Columns)]
struct SaidRow {
    session: SessionId,
    uuid: Uuid,
    at: Instant,
    author: Authorship,
    body: Body,
}

#[derive(Debug, Statement)]
#[statement(
    r#"
SELECT
  session,
  uuid,
  at,
  author,
  body
FROM
  messages
WHERE
  session = ?1
  AND author = ?2
ORDER BY
  at DESC
LIMIT
  1
"#,
    Row = SaidRow
)]
struct LastIn<'session> {
    session: &'session SessionId,
    author: Authorship,
}

#[derive(Debug, Statement)]
#[statement(
    r#"
SELECT
  session,
  uuid,
  at,
  author,
  body
FROM
  messages
"#,
    Row = SaidRow
)]
struct AllSaid;

#[derive(Debug, Default)]
struct Exchanges {
    lead: BTreeMap<SessionId, Body>,
    owned: Vec<Said>,
}

#[derive(Ours, Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Said {
    uuid: Uuid,
    at: Instant,
    body: Body,
    #[serde(skip_serializing_if = "Option::is_none")]
    asked: Option<Asked>,
}

#[derive(Ours, Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Quote {
    uuid: Uuid,
    at: Instant,
    excerpt: Body,
    #[serde(skip_serializing_if = "Option::is_none")]
    asked: Option<Asked>,
}

#[derive(Ours, Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(transparent)]
struct Asked(Body);

#[derive(Ours, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Messages(Vec<Uuid>);

#[derive(Ours, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Through(Option<Instant>);

#[derive(Deserialize, Shaped, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Number(usize);

#[derive(Ours, Debug, serde::Serialize)]
pub struct Entry {
    n: Number,
    body: Body,
}

impl Query for OwnerHistory {
    type Rows = Vec<Said>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Said>, StoreFailure> {
        SaidRow::owned(statements)
    }
}

impl From<SessionId> for LastSaid {
    fn from(session: SessionId) -> LastSaid {
        LastSaid(session)
    }
}

impl Stepping for Exchanges {
    type Item = SaidRow;

    fn stepped(self, row: SaidRow) -> Exchanges {
        let Exchanges { lead, owned } = self;
        match row.author {
            Authorship::Lead => {
                let heard = lead.into_iter().chain([(row.session, row.body)]).collect();
                Exchanges { lead: heard, owned }
            }
            Authorship::Owner => {
                let said = Said::new(row.uuid, row.at, row.body, lead.get(&row.session));
                Exchanges { owned: owned.into_iter().chain([said]).collect(), lead }
            }
        }
    }
}

impl SaidRow {
    fn last_in(
        session: &SessionId,
        author: Authorship,
        statements: &mut impl Fetches,
    ) -> Result<Vec<SaidRow>, StoreFailure> {
        statements.rows(LastIn { session, author }.prepared())
    }

    fn owned(statements: &mut impl Fetches) -> Result<Vec<Said>, StoreFailure> {
        let ordered: BTreeMap<(Instant, Uuid), SaidRow> =
            SaidRow::all(statements)?.into_iter().map(|row| ((row.at.clone(), row.uuid.clone()), row)).collect();
        Ok(Walk::stepped(Exchanges::default(), ordered.into_values()).owned)
    }

    fn all(statements: &mut impl Fetches) -> Result<Vec<SaidRow>, StoreFailure> {
        statements.rows(AllSaid.prepared())
    }
}

impl Query for LastSaid {
    type Rows = Option<Body>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Option<Body>, StoreFailure> {
        let rows = SaidRow::last_in(&self.0, Authorship::Lead, statements)?;
        Ok(rows.into_iter().next().map(|row| row.body))
    }
}

impl Said {
    #[must_use]
    pub fn quoted(&self, uuid: &Uuid, quote: &Body) -> Option<Quote> {
        let source = self.saying(quote).filter(|said| said.uuid == *uuid && !quote.to_string().is_empty());
        source.map(|said| Quote {
            uuid: said.uuid.clone(),
            at: said.at.clone(),
            excerpt: quote.clone(),
            asked: said.asked.clone(),
        })
    }

    #[must_use]
    pub fn saying(&self, passage: &impl fmt::Display) -> Option<&Said> {
        self.body.mentioning(&passage.to_string()).map(|_body| self)
    }

    #[must_use]
    pub fn referred(&self, prefix: &impl fmt::Display) -> Option<&Said> {
        let named = prefix.to_string();
        (self.uuid.to_string().get(..named.len()) == Some(named.as_str())).then_some(self)
    }

    #[must_use]
    pub fn opening(&self) -> Option<Text> {
        self.body.opening()
    }

    #[must_use]
    pub fn earlier_than(&self, at: &Instant) -> Option<&Said> {
        (self.at < *at).then_some(self)
    }

    #[must_use]
    pub fn before(stop: &Stop, history: &[Said]) -> Vec<Said> {
        history.iter().filter(|said| stop.later_than(&said.at).is_some()).cloned().collect()
    }

    #[must_use]
    pub fn short(&self) -> Citation {
        Citation::short(&self.uuid)
    }

    #[must_use]
    pub fn dated(&self) -> Citation {
        Citation(format!("{}, {}", Citation::short(&self.uuid), Citation::day(&self.at)))
    }

    pub(crate) fn new(uuid: Uuid, at: Instant, body: Body, lead: Option<&Body>) -> Said {
        let asked = body.answered(lead).map(Asked);
        Said { uuid, at, body, asked }
    }
}

impl fmt::Display for Said {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.body.fmt(formatter)
    }
}

impl Ord for Said {
    fn cmp(&self, other: &Said) -> Ordering {
        self.at.cmp(&other.at).then_with(|| self.uuid.cmp(&other.uuid))
    }
}

impl PartialOrd for Said {
    fn partial_cmp(&self, other: &Said) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Quote {
    #[must_use]
    pub fn cited(&self) -> Citation {
        let asked = self.asked.as_ref().map_or_else(String::new, |asked| format!(" (answering: {})", asked.0));
        Citation(format!("{} {} {}{asked}", Citation::short(&self.uuid), Citation::day(&self.at), self.excerpt))
    }
}

impl FromIterator<Uuid> for Messages {
    fn from_iter<Listed: IntoIterator<Item = Uuid>>(listed: Listed) -> Messages {
        Walk::stepped(Messages::default(), listed)
    }
}

impl Stepping for Messages {
    type Item = Uuid;

    fn stepped(self, uuid: Uuid) -> Messages {
        let fresh = self.0.contains(&uuid).not().then_some(uuid);
        Messages(self.0.into_iter().chain(fresh).collect())
    }
}

impl FromIterator<Messages> for Messages {
    fn from_iter<Listed: IntoIterator<Item = Messages>>(listed: Listed) -> Messages {
        listed.into_iter().flat_map(|messages| messages.0).collect()
    }
}

impl Messages {
    #[must_use]
    pub fn quoted(quotes: &[Quote]) -> Messages {
        quotes.iter().map(|quote| quote.uuid.clone()).collect()
    }

    #[must_use]
    pub fn shown_in(stop: &Stop, history: &[Said]) -> Messages {
        history.iter().filter(|said| stop.naming(&said.uuid).is_some()).map(|said| said.uuid.clone()).collect()
    }

    #[must_use]
    pub fn numbered(numbers: &[Number], messages: &[Said]) -> Messages {
        let named = numbers.iter().filter_map(|n| messages.get(n.0.checked_sub(1)?));
        named.map(|said| said.uuid.clone()).collect()
    }

    #[must_use]
    pub fn shared(&self, other: &Messages) -> Messages {
        self.0.iter().filter(|uuid| other.0.contains(uuid)).cloned().collect()
    }

    #[must_use]
    pub fn count(&self) -> Count {
        Count::of(&self.0)
    }

    #[must_use]
    pub fn quoting(&self, quote: &Quote) -> Option<&Messages> {
        self.0.contains(&quote.uuid).then_some(self)
    }

    #[must_use]
    pub fn among(&self, history: &[Said]) -> Vec<Said> {
        history.iter().filter(|said| self.0.contains(&said.uuid)).cloned().collect()
    }

    #[must_use]
    pub fn beyond(&self, history: &[Said]) -> Vec<Said> {
        history.iter().filter(|said| self.0.contains(&said.uuid).not()).cloned().collect()
    }
}

impl Through {
    #[must_use]
    pub fn filing(self, messages: &[Said]) -> Through {
        Through(self.0.max(messages.last().map(|said| said.at.clone())))
    }

    #[must_use]
    pub fn since(&self, history: &[Said]) -> Vec<Said> {
        let fresh = |said: &&Said| self.0.as_ref().is_none_or(|through| said.at > *through);
        history.iter().filter(fresh).cloned().collect()
    }
}

impl Entry {
    #[must_use]
    pub fn numbered(messages: &[Said]) -> Vec<Entry> {
        messages.iter().zip(1..).map(|(said, n)| Entry { n: Number(n), body: said.body.clone() }).collect()
    }
}

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
enum Hexed {
    #[regex("[0-9a-f]{8}(-[0-9a-f]+)*", |uuid| uuid.slice().get(..8).map(|short| Citation(short.to_owned())))]
    Short(Citation),
}

#[derive(json_derive::Foreign, Parsed, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Citation(String);

impl FromStr for Citation {
    type Err = Unread;

    fn from_str(text: &str) -> Result<Citation, Unread> {
        Whole::of(text).map(|Hexed::Short(short)| short).ok_or(Unread)
    }
}

impl Citation {
    fn short(uuid: &Uuid) -> Citation {
        let whole = uuid.to_string();
        let hexed = Whole::of(&whole);
        hexed.map_or(Citation(whole), |Hexed::Short(short)| short)
    }

    fn day(at: &Instant) -> Citation {
        let whole = at.to_string();
        Citation(match Whole::of(&whole) {
            Some(Dated::Timed(day)) => day.to_string(),
            Some(Dated::Day) | None => whole,
        })
    }
}
