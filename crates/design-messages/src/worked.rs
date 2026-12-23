use file_ports::Text;
use newtype_derive::{Deserialize, Display, Newtype, Serialize, Spelled};
use number_ports::Ordinal;
use port_derive::Op;
use store_derive::{Columns, Statement};
use store_ports::{Batch, Execute, Fetches, Query, Statement, StoreFailure, Written};
use transcript_ports::{Body, Instant, WorkingDirectory};

#[derive(Newtype, Display, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Headed(Text);

#[derive(Newtype, Display, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PullId(Ordinal);

#[derive(Newtype, Display, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectName(Text);

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DetailId(Ordinal);

#[derive(
    Spelled,
    strum::Display,
    strum::EnumString,
    serde::Serialize,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
)]
#[strum(serialize_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Open,
    Merged,
    Closed,
}

#[derive(Debug, Clone, Columns)]
pub struct Branching {
    place: WorkingDirectory,
    at: Instant,
    target: Body,
}

#[derive(Debug, Clone, Columns, Statement)]
#[statement(
    r#"
INSERT INTO
  pulls (number, branch, state)
VALUES
  (?1, ?2, ?3)
ON CONFLICT (number) DO UPDATE
SET
  state = excluded.state
WHERE
  state != excluded.state
"#
)]
pub struct PullRow {
    number: PullId,
    branch: Headed,
    state: Standing,
}

#[derive(Debug, Clone, Columns, Statement)]
#[statement(
    r#"
INSERT
  OR IGNORE INTO pull_details (pull, project, detail)
VALUES
  (?1, ?2, ?3)
"#
)]
pub struct PullDetail {
    pull: PullId,
    project: ProjectName,
    detail: DetailId,
}

#[derive(Debug, Default, Op)]
pub struct Worked {
    pulls: Vec<PullRow>,
    details: Vec<PullDetail>,
}

#[derive(Clone, Copy, Debug, Op, Statement)]
#[statement(
    r#"
SELECT
  c.place AS "place!",
  c.at,
  t.target AS "target!"
FROM
  tool_uses t
  JOIN calls c ON c.message = t.message
WHERE
  t.name = 'Bash'
  AND c.place IS NOT NULL
  AND (
    t.target LIKE '%worktree add%'
    OR t.target LIKE '%switch -%'
    OR t.target LIKE '%checkout -%'
  )
ORDER BY
  c.at
"#,
    Row = Branching
)]
pub struct Branchings;

#[derive(Clone, Copy, Debug, Op, Statement)]
#[statement(
    r#"
SELECT
  number,
  branch,
  state
FROM
  pulls
ORDER BY
  number
"#,
    Row = PullRow
)]
pub struct Pulls;

#[derive(Clone, Copy, Debug, Op, Statement)]
#[statement(
    r#"
SELECT
  pull,
  project,
  detail
FROM
  pull_details
"#,
    Row = PullDetail
)]
pub struct PullDetails;

impl Worked {
    #[must_use]
    pub fn new(pulls: Vec<PullRow>, details: Vec<PullDetail>) -> Worked {
        Worked { pulls, details }
    }
}

impl DetailId {
    pub fn counted<Held>(self, built: impl FnOnce(Ordinal) -> Held) -> Held {
        built(self.0)
    }
}

impl Branching {
    pub fn made<'held, Held>(
        &'held self,
        built: impl FnOnce(&'held WorkingDirectory, &'held Instant, &'held Body) -> Held,
    ) -> Held {
        built(&self.place, &self.at, &self.target)
    }
}

impl PullRow {
    #[must_use]
    pub fn new(number: PullId, branch: Headed, state: Standing) -> PullRow {
        PullRow { number, branch, state }
    }

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(PullId, &'held Headed, Standing) -> Held) -> Held {
        built(self.number, &self.branch, self.state)
    }
}

impl PullDetail {
    #[must_use]
    pub fn new(pull: PullId, project: ProjectName, detail: DetailId) -> PullDetail {
        PullDetail { pull, project, detail }
    }

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(PullId, &'held ProjectName, DetailId) -> Held) -> Held {
        built(self.pull, &self.project, self.detail)
    }
}

impl Batch for Worked {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        let Worked { pulls, details } = self;
        let pulled = pulls.iter().map(PullRow::prepared);
        statements.written(pulled.chain(details.iter().map(PullDetail::prepared)))
    }
}

impl Query for Branchings {
    type Rows = Vec<Branching>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Branching>, StoreFailure> {
        statements.rows(self.prepared())
    }
}

impl Query for Pulls {
    type Rows = Vec<PullRow>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<PullRow>, StoreFailure> {
        statements.rows(self.prepared())
    }
}

impl Query for PullDetails {
    type Rows = Vec<PullDetail>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<PullDetail>, StoreFailure> {
        statements.rows(self.prepared())
    }
}
