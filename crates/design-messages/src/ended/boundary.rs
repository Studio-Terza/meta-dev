use port_derive::Op;
use store_derive::{Columns, Statement};
use store_ports::{Fetches, Query, Statement, StoreFailure};
use transcript_ports::TaskId;

#[derive(Clone, Copy, Debug, Op)]
pub struct EndedTasks;

#[derive(Debug, Statement)]
#[statement(
    r#"
SELECT
  task
FROM
  ended
"#,
    Row = EndedRow
)]
struct AllEnded;

#[derive(Clone, Debug, PartialEq, Eq, Columns, Statement)]
#[statement(
    r#"
INSERT
  OR IGNORE INTO ended (task)
VALUES
  (?1)
"#
)]
pub(crate) struct EndedRow {
    task: TaskId,
}

impl EndedRow {
    pub(crate) fn new(task: TaskId) -> EndedRow {
        EndedRow { task }
    }
}

impl Query for EndedTasks {
    type Rows = Vec<TaskId>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<TaskId>, StoreFailure> {
        let rows = statements.rows(AllEnded.prepared())?;
        Ok(rows.into_iter().map(|row| row.task).collect())
    }
}
