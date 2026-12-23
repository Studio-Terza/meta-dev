use std::fmt::Debug;

use newtype::{Checked, Passed, Wrapping};
use newtype_derive::{Display, Newtype};
use store_derive::{Columns, Schema, Statement};
use store_ports::{ColumnFailure, Columns, Prepared, Schema, Statement};

#[derive(Schema, Debug)]
#[schema("schema.sql")]
struct Tasks;

#[derive(Debug, thiserror::Error)]
#[error("a task is named by at least one letter")]
struct Unnamed;

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
struct Task(String);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
struct Shown(String);

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Said(&'static str);

#[derive(Columns, Statement, Clone, Debug, PartialEq, Eq)]
#[statement(
    r#"
INSERT
  OR IGNORE INTO overruns (task)
VALUES
  (?1)
"#
)]
struct OverrunRow {
    task: Task,
}

#[derive(Statement, Debug)]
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

#[derive(Debug)]
struct Spelled;

impl Checked for Task {
    type Error = Unnamed;

    fn checked(name: &Self::Inner) -> Result<Passed, Unnamed> {
        name.chars().next().map(|_first| Passed).ok_or(Unnamed)
    }
}

impl Spelled {
    fn of<Row: Debug>(prepared: &Prepared<Row>) -> Shown {
        Shown::new(format!("{prepared:?}"))
    }

    fn row(task: Task) -> OverrunRow {
        OverrunRow { task }
    }

    fn read(task: Said) -> Result<Task, ColumnFailure> {
        let raw = OverrunRowRaw { task: String::from(task.taken()) };
        OverrunRow::from_raw(raw).map(|row| row.task)
    }
}

#[test]
fn a_derived_statement_spells_the_sql_it_names_and_binds_its_fields_in_order() {
    let named = Task::try_new(String::from("a worker"));
    let prepared = named.map(|task| Spelled::of(&Spelled::row(task).prepared()));
    assert!(prepared.as_ref().is_ok_and(|shown| shown.to_string().contains("OR IGNORE INTO overruns (task)")));
    assert!(prepared.as_ref().is_ok_and(|shown| shown.to_string().contains(r#"Text("a worker")"#)));
}

#[test]
fn a_derived_statement_that_names_a_row_reads_the_columns_the_cache_describes() {
    let read: Prepared<OverrunRow> = OverrunTasks.prepared();
    let shown = Spelled::of(&read);
    assert!(shown.to_string().contains("SELECT"));
    assert!(shown.to_string().contains("arguments: []"));
}

#[test]
fn a_derived_schema_opens_a_store_with_the_statements_its_file_holds() {
    assert_eq!(<Tasks as Schema>::SQL, "CREATE TABLE IF NOT EXISTS tasks (name TEXT PRIMARY KEY) STRICT;\n");
}

#[test]
fn a_derived_columns_row_reads_back_from_the_raw_columns_the_store_stored() {
    let read = Spelled::read(Said::new("a worker"));
    let refused = Spelled::read(Said::new(""));
    assert!(read.is_ok_and(|task| task.taken() == "a worker"));
    assert!(refused.is_err());
}
