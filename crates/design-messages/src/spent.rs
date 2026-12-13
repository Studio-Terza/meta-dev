use grammar::Grammar;
use grammar::day::Day as Dated;
use newtype::{Checked, Passed};
use newtype_derive::{Display, Newtype, Serialize};
use port_derive::Op;
use store_derive::{Columns, Statement};
use store_ports::{Fetches, Query, Statement, StoreFailure};
use transcript_ports::{
    Body, Instant, MessageId, ModelName, SessionId, Tokens, ToolName, Trigger, Uuid, WorkingDirectory,
};

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub struct Day(String);

#[derive(Debug, thiserror::Error)]
#[error("a day is written YYYY-MM-DD")]
pub struct Undated;

pipeline::measured! {
    #[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Millis(i64);
}

#[derive(Clone, Debug, Op, Statement)]
#[statement(
    r#"
SELECT
  c.message,
  c.session,
  c.at,
  c.model,
  c.fresh,
  c.written,
  c.read,
  c.output,
  c.place,
  o.uuid AS "opening?",
  o.trigger AS "trigger?",
  CAST(round((julianday(c.at) - julianday(o.at)) * 86400000.0) AS INTEGER) AS "elapsed?: i64"
FROM
  calls c
  LEFT JOIN openings o ON o.session = c.session
  AND o.uuid = (
    SELECT
      uuid
    FROM
      openings
    WHERE
      session = c.session
      AND at <= c.at
    ORDER BY
      at DESC
    LIMIT
      1
  )
WHERE
  date(c.at) = coalesce(?1, date(c.at))
ORDER BY
  c.session,
  c.at
"#,
    Row = CallSpent
)]
pub struct DayCalls {
    day: Option<Day>,
}

#[derive(Clone, Debug, Op, Statement)]
#[statement(
    r#"
SELECT
  t.message,
  t.name,
  t.target
FROM
  tool_uses t
  JOIN calls c ON c.message = t.message
WHERE
  date(c.at) = coalesce(?1, date(c.at))
"#,
    Row = ToolSpent
)]
pub struct DayTools {
    day: Option<Day>,
}

#[derive(Debug, Columns)]
pub struct CallSpent {
    message: MessageId,
    session: SessionId,
    at: Instant,
    model: ModelName,
    fresh: Tokens,
    written: Tokens,
    read: Tokens,
    output: Tokens,
    place: Option<WorkingDirectory>,
    opening: Option<Uuid>,
    trigger: Option<Trigger>,
    elapsed: Option<Millis>,
}

#[derive(Debug, Columns)]
pub struct ToolSpent {
    message: MessageId,
    name: ToolName,
    target: Option<Body>,
}

impl Checked for Day {
    type Error = Undated;

    fn checked(text: &Self::Inner) -> Result<Passed, Undated> {
        Dated::read(text).map(|_day| Passed).ok_or(Undated)
    }
}

impl From<Option<Day>> for DayCalls {
    fn from(day: Option<Day>) -> DayCalls {
        DayCalls { day }
    }
}

impl From<Option<Day>> for DayTools {
    fn from(day: Option<Day>) -> DayTools {
        DayTools { day }
    }
}

impl Query for DayCalls {
    type Rows = Vec<CallSpent>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<CallSpent>, StoreFailure> {
        statements.rows(self.prepared())
    }
}

impl Query for DayTools {
    type Rows = Vec<ToolSpent>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<ToolSpent>, StoreFailure> {
        statements.rows(self.prepared())
    }
}

impl CallSpent {
    pub fn made<'held, Held>(
        &'held self,
        built: impl FnOnce(&'held MessageId, &'held SessionId, &'held Instant, &'held ModelName) -> Held,
    ) -> Held {
        built(&self.message, &self.session, &self.at, &self.model)
    }

    pub fn spending<Held>(&self, built: impl FnOnce(Tokens, Tokens, Tokens, Tokens) -> Held) -> Held {
        built(self.fresh, self.written, self.read, self.output)
    }

    pub fn placed<'held, Held>(
        &'held self,
        built: impl FnOnce(Option<&'held WorkingDirectory>, Option<&'held Uuid>, Option<Trigger>, Option<Millis>) -> Held,
    ) -> Held {
        built(self.place.as_ref(), self.opening.as_ref(), self.trigger, self.elapsed)
    }
}

impl Millis {
    #[must_use]
    pub fn after(self, before: &[Millis]) -> Millis {
        let latest = before.iter().copied().max().unwrap_or_default();
        Millis(self.0.saturating_sub(latest.0).max(0))
    }
}

impl ToolSpent {
    pub fn made<'held, Held>(
        &'held self,
        built: impl FnOnce(&'held MessageId, &'held ToolName, Option<&'held Body>) -> Held,
    ) -> Held {
        built(&self.message, &self.name, self.target.as_ref())
    }
}
