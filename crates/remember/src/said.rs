use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Not;

use console_ports::Shown;
use grammar::Whole;
use json_derive::{Ours, Shaped};
use logos::Logos;
use newtype_derive::{Deserialize, Serialize};
use pipeline::{Count, Stepping, Walk};
use port_derive::Op;
use store_derive::{Columns, Statement};
use store_ports::{Fetches, Query, Statement, StoreFailure};
use transcript_ports::{Authorship, Body, Instant, SessionId, Stop, Uuid};

#[derive(Clone, Copy, Debug, Op)]
pub struct OwnerHistory;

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
    asked: Option<Body>,
}

#[derive(Ours, Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Quote {
    uuid: Uuid,
    at: Instant,
    excerpt: Body,
    #[serde(skip_serializing_if = "Option::is_none")]
    asked: Option<Body>,
}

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

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
enum Shortened {
    #[regex("[0-9a-f]{8}(-[0-9a-f]+)*", |uuid| uuid.slice().get(..8).map(Shown::said))]
    #[regex("[0-9]{4}-[0-9]{2}-[0-9]{2}T[^\n]*", |at| at.slice().get(..10).map(Shown::said), allow_greedy = true)]
    To(Shown),
}

impl Shortened {
    fn of(whole: &impl fmt::Display) -> Shown {
        Whole::of(&whole.to_string()).map_or_else(|| Shown::said(whole), |Shortened::To(short)| short)
    }
}

impl Query for OwnerHistory {
    type Rows = Vec<Said>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Said>, StoreFailure> {
        let rows: Vec<SaidRow> = statements.rows(AllSaid.prepared())?;
        let ordered: BTreeMap<(Instant, Uuid), SaidRow> =
            rows.into_iter().map(|row| ((row.at.clone(), row.uuid.clone()), row)).collect();
        Ok(Walk::stepped(Exchanges::default(), ordered.into_values()).owned)
    }
}

impl Stepping for Exchanges {
    type Item = SaidRow;

    fn stepped(self, row: SaidRow) -> Exchanges {
        let Exchanges { lead, owned } = self;
        let SaidRow { session, uuid, at, author, body } = row;
        match author {
            Authorship::Lead => Exchanges { lead: lead.into_iter().chain([(session, body)]).collect(), owned },
            Authorship::Owner => {
                let asked = body.answered(lead.get(&session));
                Exchanges { owned: owned.into_iter().chain([Said { uuid, at, body, asked }]).collect(), lead }
            }
        }
    }
}

impl Said {
    #[must_use]
    pub fn quoted(&self, uuid: &Uuid, quote: &Body) -> Option<Quote> {
        let held = self.body.mentioning(&quote.to_string()).is_some();
        (held && self.uuid == *uuid && !quote.to_string().is_empty()).then(|| Quote {
            uuid: self.uuid.clone(),
            at: self.at.clone(),
            excerpt: quote.clone(),
            asked: self.asked.clone(),
        })
    }

    #[must_use]
    pub fn before(stop: &Stop, history: &[Said]) -> Vec<Said> {
        history.iter().filter(|said| stop.later_than(&said.at).is_some()).cloned().collect()
    }

    #[must_use]
    pub fn dated(&self) -> Shown {
        Shown::said(format_args!("{}, {}", Shortened::of(&self.uuid), Shortened::of(&self.at)))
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

impl fmt::Display for Quote {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let asked = self.asked.as_ref().map_or_default(|asked| format!(" (answering: {asked})"));
        write!(formatter, "{} {} {}{asked}", Shortened::of(&self.uuid), Shortened::of(&self.at), self.excerpt)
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
    pub fn holding(&self, said: &Said) -> Option<&Messages> {
        self.0.contains(&said.uuid).then_some(self)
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
