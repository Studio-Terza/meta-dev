use std::collections::BTreeMap;

use grammar::prose::Prose;
use invariants::Ignoring;
use newtype::{Deserialize, Newtype, Ours, Serialize};
use port_core::Op;
use store_ports::{Columns, Fetches, Query, StoreFailure};
use transcript_ports::{Authorship, Body, Instant, SessionId, Uuid};

use crate::boundary::ignored::Ignored;

#[derive(Clone, Copy, Debug, Op)]
pub struct OwnerHistory;

#[derive(Clone, Debug, Op)]
pub struct LastSaid(SessionId);

#[derive(Debug, Columns)]
struct SaidRow {
    uuid: Uuid,
    at: Instant,
    author: Authorship,
    body: Body,
}

#[derive(Debug, Default)]
struct Exchanges {
    lead: Option<Body>,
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

#[derive(Ours, Debug, serde::Serialize)]
pub struct Numbered<'said> {
    n: Position,
    at: &'said Instant,
    sentences: BTreeMap<Position, Body>,
    #[serde(skip_serializing_if = "Option::is_none")]
    asked: Option<&'said Asked>,
}

#[derive(Newtype, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Position(usize);

#[derive(Debug, serde::Deserialize)]
pub struct Passage(Position, Position, Position);

impl Passage {
    #[must_use]
    pub fn cut(&self, shown: &[Said]) -> Option<Quote> {
        let Passage(number, first, last) = *self;
        shown.get(number.0)?.cut(first, last)
    }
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

impl Exchanges {
    fn heard(self, row: SaidRow) -> Exchanges {
        match row.author {
            Authorship::Lead => Exchanges { lead: Some(row.body), ..self },
            Authorship::Owner => {
                let said = Said::new(row.uuid, row.at, row.body, self.lead.as_ref());
                let mut owned = self.owned;
                owned.push(said);
                Exchanges { owned, ..self }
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
        statements.rows(store_ports::query!(
            SaidRow,
            r#"
SELECT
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
            session: SessionId,
            author: Authorship
        ))
    }

    fn owned(statements: &mut impl Fetches) -> Result<Vec<Said>, StoreFailure> {
        let ordered: BTreeMap<(Instant, Uuid), SaidRow> =
            SaidRow::all(statements)?.into_iter().map(|row| ((row.at.clone(), row.uuid.clone()), row)).collect();
        Ok(ordered.into_values().fold(Exchanges::default(), Exchanges::heard).owned)
    }

    fn all(statements: &mut impl Fetches) -> Result<Vec<SaidRow>, StoreFailure> {
        statements.rows(store_ports::query!(
            SaidRow,
            r#"
SELECT
  uuid,
  at,
  author,
  body
FROM
  messages
"#
        ))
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
    const WIDEST: usize = 1;

    #[must_use]
    pub fn numbered(history: &[Said]) -> Vec<Numbered<'_>> {
        history.iter().enumerate().map(|(number, said)| said.numbering(Position(number))).collect()
    }

    fn numbering(&self, number: Position) -> Numbered<'_> {
        let sentences =
            Prose::from(self.body.read()).sentences().into_iter().enumerate().filter_map(|(at, sentence)| {
                Some((Position(at), Body::try_new(String::from(sentence)).ignoring(Ignored::Uncut)?))
            });
        Numbered { n: number, at: &self.at, sentences: sentences.collect(), asked: self.asked.as_ref() }
    }

    fn cut(&self, first: Position, last: Position) -> Option<Quote> {
        let widest = last.0.min(first.0.saturating_add(Said::WIDEST));
        let span = Prose::from(self.body.read()).between(first.0, widest)?;
        let excerpt = Body::try_new(String::from(span)).ignoring(Ignored::Uncut)?;
        Some(Quote { uuid: self.uuid.clone(), at: self.at.clone(), excerpt, asked: self.asked.clone() })
    }

    pub(crate) fn new(uuid: Uuid, at: Instant, body: Body, lead: Option<&Body>) -> Said {
        let asked = body.answered(lead).ignoring(Ignored::Unasked).flatten().map(Asked);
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
