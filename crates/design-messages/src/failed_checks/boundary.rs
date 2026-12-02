use gh_ports::{CheckName, CommitSha, PullNumber};
use port_core::Op;
use store_ports::{Batch, Columns, Execute, Fetches, Prepared, Query, StoreFailure, Written};

#[derive(Clone, Copy, Debug, Op)]
pub struct FailedBefore {
    pull: PullNumber,
    head: CommitSha,
}

#[derive(Debug, Op)]
pub struct Failing {
    pull: PullNumber,
    head: CommitSha,
    checks: Vec<CheckName>,
}

impl FailedBefore {
    #[must_use]
    pub fn new(pull: PullNumber, head: CommitSha) -> FailedBefore {
        FailedBefore { pull, head }
    }
}

impl Failing {
    #[must_use]
    pub fn new(pull: PullNumber, head: CommitSha, checks: Vec<CheckName>) -> Failing {
        Failing { pull, head, checks }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Columns)]
struct FailedCheckRow {
    name: CheckName,
}

impl FailedBefore {
    fn cleared(pull: PullNumber) -> Prepared<()> {
        store_ports::query!(
            r#"
DELETE FROM failed_checks
WHERE
  pull = ?1
"#,
            pull: PullNumber
        )
    }

    fn inserted(pull: PullNumber, head: CommitSha, name: &CheckName) -> Prepared<()> {
        store_ports::query!(
            r#"
INSERT
  OR IGNORE INTO failed_checks (pull, head, name)
VALUES
  (?1, ?2, ?3)
"#,
            pull: PullNumber,
            head: CommitSha,
            name: CheckName
        )
    }
}

impl Batch for Failing {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        let Failing { pull, head, checks } = self;
        let rows = [FailedBefore::cleared(pull)]
            .into_iter()
            .chain(checks.iter().map(|name| FailedBefore::inserted(pull, head, name)));
        statements.written(rows)
    }
}

impl Query for FailedBefore {
    type Rows = Vec<CheckName>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<CheckName>, StoreFailure> {
        let FailedBefore { pull, head } = self;
        let rows = statements.rows(store_ports::query!(
            FailedCheckRow,
            r#"
SELECT
  name
FROM
  failed_checks
WHERE
  pull = ?1
  AND head = ?2
ORDER BY
  name
"#,
            pull: PullNumber,
            head: CommitSha
        ))?;
        Ok(rows.into_iter().map(|row| row.name).collect())
    }
}
