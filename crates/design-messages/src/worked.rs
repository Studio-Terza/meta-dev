use newtype::{Newtype, Serialize, Spelled};
use port_core::Op;
use store_ports::{Batch, Columns, Execute, Fetches, Prepared, Query, StoreFailure, Written};
use transcript_ports::{Body, Instant, WorkingDirectory};

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Headed(String);

#[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PullId(i64);

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectName(String);

#[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DetailId(i64);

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

#[derive(Debug, Clone, Columns)]
pub struct PullRow {
    number: PullId,
    branch: Headed,
    state: Standing,
}

#[derive(Debug, Clone, Columns)]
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

#[derive(Clone, Copy, Debug, Op)]
pub struct Branchings;

#[derive(Clone, Copy, Debug, Op)]
pub struct Pulls;

#[derive(Clone, Copy, Debug, Op)]
pub struct PullDetails;

impl Worked {
    #[must_use]
    pub fn new(pulls: Vec<PullRow>, details: Vec<PullDetail>) -> Worked {
        Worked { pulls, details }
    }
}

impl Branching {
    #[must_use]
    pub fn place(&self) -> &WorkingDirectory {
        &self.place
    }

    #[must_use]
    pub fn at(&self) -> &Instant {
        &self.at
    }

    #[must_use]
    pub fn target(&self) -> &Body {
        &self.target
    }
}

impl PullRow {
    #[must_use]
    pub fn new(number: PullId, branch: Headed, state: Standing) -> PullRow {
        PullRow { number, branch, state }
    }

    #[must_use]
    pub fn number(&self) -> PullId {
        self.number
    }

    #[must_use]
    pub fn branch(&self) -> &Headed {
        &self.branch
    }

    #[must_use]
    pub fn state(&self) -> Standing {
        self.state
    }

    fn upserted(&self) -> Prepared<()> {
        let PullRow { number, branch, state } = self;
        store_ports::query!(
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
"#,
            number: PullId,
            branch: Headed,
            state: Standing
        )
    }
}

impl PullDetail {
    #[must_use]
    pub fn new(pull: PullId, project: ProjectName, detail: DetailId) -> PullDetail {
        PullDetail { pull, project, detail }
    }

    #[must_use]
    pub fn pull(&self) -> PullId {
        self.pull
    }

    #[must_use]
    pub fn project(&self) -> &ProjectName {
        &self.project
    }

    #[must_use]
    pub fn detail(&self) -> DetailId {
        self.detail
    }

    fn inserted(&self) -> Prepared<()> {
        let PullDetail { pull, project, detail } = self;
        store_ports::query!(
            r#"
INSERT
  OR IGNORE INTO pull_details (pull, project, detail)
VALUES
  (?1, ?2, ?3)
"#,
            pull: PullId,
            project: ProjectName,
            detail: DetailId
        )
    }
}

impl Batch for Worked {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        let Worked { pulls, details } = self;
        let pulled = pulls.iter().map(PullRow::upserted);
        statements.written(pulled.chain(details.iter().map(PullDetail::inserted)))
    }
}

impl Query for Branchings {
    type Rows = Vec<Branching>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Branching>, StoreFailure> {
        statements.rows(store_ports::query!(
            Branching,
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
        ))
    }
}

impl Query for Pulls {
    type Rows = Vec<PullRow>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<PullRow>, StoreFailure> {
        statements.rows(store_ports::query!(
            PullRow,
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
        ))
    }
}

impl Query for PullDetails {
    type Rows = Vec<PullDetail>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<PullDetail>, StoreFailure> {
        statements.rows(store_ports::query!(
            PullDetail,
            r#"
SELECT
  pull,
  project,
  detail
FROM
  pull_details
"#,
        ))
    }
}
