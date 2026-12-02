use gh_ports::PullNumber;
use newtype::{Checked, CheckedDeserialize, Display, Newtype, Serialize};
use port_core::Op;
use store_ports::{Batch, Columns, Execute, Fetches, Query, StoreFailure, Written};

#[derive(Clone, Copy, Debug, Op)]
pub struct Reporter {
    pull: PullNumber,
}

#[derive(Debug, Op)]
pub struct Reported {
    pull: PullNumber,
    agent: AgentId,
}

#[derive(Newtype, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub struct AgentId(String);

#[derive(Debug, thiserror::Error)]
#[error("an agent id is blank or holds a control character")]
pub struct Unidentified;

#[derive(Clone, Debug, PartialEq, Eq, Columns)]
struct ReporterRow {
    agent: AgentId,
}

impl Reporter {
    #[must_use]
    pub fn new(pull: PullNumber) -> Reporter {
        Reporter { pull }
    }
}

impl Reported {
    #[must_use]
    pub fn new(pull: PullNumber, agent: AgentId) -> Reported {
        Reported { pull, agent }
    }
}

impl Checked for AgentId {
    type Error = Unidentified;

    fn checked(text: &String) -> Result<&String, Unidentified> {
        let named = text.chars().next().is_some() && text.chars().all(|letter| !letter.is_control());
        named.then_some(text).ok_or(Unidentified)
    }
}

impl Batch for Reported {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        let Reported { pull, agent } = self;
        statements.written([store_ports::query!(
            r#"
INSERT
  OR REPLACE INTO reporters (pull, agent)
VALUES
  (?1, ?2)
"#,
            pull: PullNumber,
            agent: AgentId
        )])
    }
}

impl Query for Reporter {
    type Rows = Option<AgentId>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Option<AgentId>, StoreFailure> {
        let Reporter { pull } = self;
        let rows = statements.rows(store_ports::query!(
            ReporterRow,
            r#"
SELECT
  agent
FROM
  reporters
WHERE
  pull = ?1
"#,
            pull: PullNumber
        ))?;
        Ok(rows.into_iter().next().map(|row| row.agent))
    }
}
