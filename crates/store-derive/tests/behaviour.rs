use std::fmt::Debug;

use file_ports::Text;
use newtype::{Checked, Passed, Wrapping};
use newtype_derive::Newtype;
use store_derive::{Columns, Schema, Statement};
use store_ports::{ColumnFailure, Columns, Prepared, Schema, Sql, Statement};

#[derive(Schema, Debug)]
#[schema("schema.sql")]
struct Tasks;

#[derive(Debug, thiserror::Error)]
#[error("a task is named by at least one letter")]
struct Unnamed;

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
struct Task(Text);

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
        (*name != Text::default()).then_some(Passed).ok_or(Unnamed)
    }
}

impl Spelled {
    fn of<Row: Debug>(prepared: &Prepared<Row>) -> Text {
        Text::told(&format_args!("{prepared:?}"))
    }

    fn read(task: Text) -> Result<Task, ColumnFailure> {
        OverrunRow::from_raw(OverrunRowRaw { task }).map(|row| row.task)
    }
}

#[test]
fn a_derived_statement_spells_the_sql_it_names_and_binds_its_fields_in_order() {
    let named = Task::try_new(Text::from("a worker"));
    let prepared = named.map(|task| Spelled::of(&OverrunRow { task }.prepared()));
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
    assert_eq!(Tasks::sql(), Sql::new("CREATE TABLE IF NOT EXISTS tasks (name TEXT PRIMARY KEY) STRICT;\n"));
}

#[test]
fn a_derived_columns_row_reads_back_from_the_raw_columns_the_store_stored() {
    let read = Spelled::read(Text::from("a worker"));
    let refused = Spelled::read(Text::default());
    assert!(read.is_ok_and(|task| task.taken() == Text::from("a worker")));
    assert!(refused.is_err());
}
