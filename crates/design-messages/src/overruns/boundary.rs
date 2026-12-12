use store_derive::{Columns, Statement};
use store_ports::{Batch, Execute, Fetches, Query, Statement, StoreFailure, Written};
use transcript_ports::Body;

use super::{Overran, Overruns};

#[derive(Clone, Debug, PartialEq, Eq, Columns, Statement)]
#[statement(
    r#"
INSERT
  OR IGNORE INTO overruns (task)
VALUES
  (?1)
"#
)]
struct OverrunRow {
    task: Body,
}

#[derive(Debug, Statement)]
#[statement(
    r#"
SELECT
  task
FROM
  overruns
"#,
    Row = OverrunRow
)]
struct OverrunTasks;

impl Batch for Overran {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        let Overran(tasks) = self;
        let rows: Vec<OverrunRow> = tasks.into_iter().map(|task| OverrunRow { task }).collect();
        statements.written(rows.iter().map(OverrunRow::prepared))
    }
}

impl Query for Overruns {
    type Rows = Vec<Body>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Body>, StoreFailure> {
        let rows = statements.rows(OverrunTasks.prepared())?;
        Ok(rows.into_iter().map(|row| row.task).collect())
    }
}
