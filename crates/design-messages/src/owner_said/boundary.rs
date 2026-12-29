use std::collections::BTreeMap;

use grammar::Whole;
use json_derive::Ours;
use logos::Logos;
use newtype::{Newtype, Wrapping};
use newtype_derive::{Display, Newtype, Serialize};
use pipeline::{Stepping, Walk};
use port_derive::Op;
use store_derive::{Columns, Statement};
use store_ports::{Fetches, Query, Statement, StoreFailure};
use transcript_ports::{Authorship, Body, Instant, SessionId, Uuid};

use crate::spent::Dated;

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

#[derive(Ours, Clone, Debug, PartialEq, serde::Serialize)]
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

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq)]
struct Asked(Body);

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

impl From<SaidRow> for Said {
    fn from(row: SaidRow) -> Said {
        Said::new(row.uuid, row.at, row.body, None)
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
        Ok(rows.into_iter().next().map(|row| Said::from(row).body))
    }
}

impl Said {
    #[must_use]
    pub fn quoted(&self, uuid: &Uuid, quote: &Body) -> Option<Quote> {
        let body: &str = self.body.read();
        let excerpt: &str = quote.read();
        (self.uuid == *uuid)
            .then_some(excerpt)
            .and_then(|text| text.chars().next())
            .filter(|_| body.contains(excerpt))
            .map(|_| Quote {
                uuid: self.uuid.clone(),
                at: self.at.clone(),
                excerpt: quote.clone(),
                asked: self.asked.clone(),
            })
    }

    pub(crate) fn new(uuid: Uuid, at: Instant, body: Body, lead: Option<&Body>) -> Said {
        let asked = body.answered(lead).map(Asked);
        Said { uuid, at, body, asked }
    }
}

impl AsRef<Uuid> for Said {
    fn as_ref(&self) -> &Uuid {
        &self.uuid
    }
}

impl AsRef<Instant> for Said {
    fn as_ref(&self) -> &Instant {
        &self.at
    }
}

impl AsRef<Body> for Said {
    fn as_ref(&self) -> &Body {
        &self.body
    }
}

impl AsRef<Uuid> for Quote {
    fn as_ref(&self) -> &Uuid {
        &self.uuid
    }
}

impl AsRef<Instant> for Quote {
    fn as_ref(&self) -> &Instant {
        &self.at
    }
}

impl Quote {
    #[must_use]
    pub fn cited(&self) -> Citation {
        let asked = self.asked.as_ref().map_or_else(String::new, |asked| format!(" (answering: {})", asked.0));
        Citation::new(format!("{} {} {}{asked}", Cited::short(&self.uuid), Cited::day(&self.at), self.excerpt))
    }
}

#[derive(Debug)]
pub struct Cited;

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Hexed {
    #[regex("[0-9a-f]{8}(-[0-9a-f]+)*", |uuid| uuid.slice().get(..8).map(|short| Citation(short.to_owned())))]
    Short(Citation),
}

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Citation(String);

impl Cited {
    #[must_use]
    pub fn short(uuid: &Uuid) -> Citation {
        let whole: &str = uuid.inner();
        Whole::exactly(whole).map_or_else(|| Citation(whole.to_owned()), |[Hexed::Short(short)]| short)
    }

    #[must_use]
    pub fn day(at: &Instant) -> Citation {
        let whole: &str = at.inner();
        Citation(match Whole::exactly(whole) {
            Some([Dated::Timed(day)]) => day.inner().clone(),
            Some([Dated::Day]) | None => whole.to_owned(),
        })
    }
}
