use grammar::Grammar;
use grammar::day::Day as Dated;
use newtype::{Checked, Newtype, Serialize};
use port_core::Op;
use store_ports::{Columns, Fetches, Query, StoreFailure};
use transcript_ports::{
    Body, Instant, MessageId, ModelName, SessionId, Spend, Tokens, ToolName, Trigger, Uuid, WorkingDirectory,
};

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub struct Day(String);

#[derive(Debug, thiserror::Error)]
#[error("a day is written YYYY-MM-DD")]
pub struct Undated;

#[derive(Newtype, Serialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Millis(i64);

#[derive(Clone, Debug, Op)]
pub struct DayCalls(Option<Day>);

#[derive(Clone, Debug, Op)]
pub struct DayTools(Option<Day>);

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

    fn checked(text: &String) -> Result<&String, Undated> {
        Dated::read(text).map(|_day| text).ok_or(Undated)
    }
}

impl From<Option<Day>> for DayCalls {
    fn from(day: Option<Day>) -> DayCalls {
        DayCalls(day)
    }
}

impl From<Option<Day>> for DayTools {
    fn from(day: Option<Day>) -> DayTools {
        DayTools(day)
    }
}

impl Query for DayCalls {
    type Rows = Vec<CallSpent>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<CallSpent>, StoreFailure> {
        let DayCalls(day) = self;
        statements.rows(store_ports::query!(
            CallSpent,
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
            day: Option<Day>
        ))
    }
}

impl Query for DayTools {
    type Rows = Vec<ToolSpent>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<ToolSpent>, StoreFailure> {
        let DayTools(day) = self;
        statements.rows(store_ports::query!(
            ToolSpent,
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
            day: Option<Day>
        ))
    }
}

impl CallSpent {
    #[must_use]
    pub fn message(&self) -> &MessageId {
        &self.message
    }

    #[must_use]
    pub fn session(&self) -> &SessionId {
        &self.session
    }

    #[must_use]
    pub fn at(&self) -> &Instant {
        &self.at
    }

    #[must_use]
    pub fn model(&self) -> &ModelName {
        &self.model
    }

    #[must_use]
    pub fn spent(&self, spend: Spend) -> Tokens {
        match spend {
            Spend::Fresh => self.fresh,
            Spend::Written => self.written,
            Spend::Read => self.read,
            Spend::Output => self.output,
        }
    }

    #[must_use]
    pub fn place(&self) -> Option<&WorkingDirectory> {
        self.place.as_ref()
    }

    #[must_use]
    pub fn opening(&self) -> Option<&Uuid> {
        self.opening.as_ref()
    }

    #[must_use]
    pub fn trigger(&self) -> Option<Trigger> {
        self.trigger
    }

    #[must_use]
    pub fn elapsed(&self) -> Option<Millis> {
        self.elapsed
    }
}

impl ToolSpent {
    #[must_use]
    pub fn message(&self) -> &MessageId {
        &self.message
    }

    #[must_use]
    pub fn name(&self) -> &ToolName {
        &self.name
    }

    #[must_use]
    pub fn target(&self) -> Option<&Body> {
        self.target.as_ref()
    }
}
