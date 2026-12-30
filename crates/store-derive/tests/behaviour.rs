use std::str::FromStr;

use newtype::Newtype;
use newtype_derive::{Newtype, Parsed};
use store_derive::{Column, Columns, Statement};
use store_ports::{Argument, Column, ColumnFailure, Columns, Prepared, Statement};

#[derive(Debug, thiserror::Error)]
#[error("a task is named by at least one letter")]
struct Unnamed;

#[derive(Parsed, Column, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
struct Task(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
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

#[derive(store_derive::Spelled, strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Mine,
}

#[derive(Debug)]
struct Spelled;

impl FromStr for Task {
    type Err = Unnamed;

    fn from_str(name: &str) -> Result<Task, Unnamed> {
        name.chars().next().map(|_first| Task(name.to_owned())).ok_or(Unnamed)
    }
}

impl Spelled {
    fn of<Row: std::fmt::Debug>(prepared: &Prepared<Row>) -> Shown {
        Shown::new(format!("{prepared:?}"))
    }

    fn row(task: Task) -> OverrunRow {
        OverrunRow { task }
    }

    fn read(task: Said) -> Result<Task, ColumnFailure> {
        let raw = OverrunRowRaw { task: String::from(task.0) };
        OverrunRow::from_raw(raw).map(|row| row.task)
    }
}

#[test]
fn a_derived_statement_spells_the_sql_it_names_and_binds_its_fields_in_order() {
    let named = "a worker".parse::<Task>();
    let prepared = named.map(|task| Spelled::of(&Spelled::row(task).prepared()));
    assert!(prepared.as_ref().is_ok_and(|shown| shown.0.contains("OR IGNORE INTO overruns (task)")));
    assert!(prepared.as_ref().is_ok_and(|shown| shown.0.contains(r#"Text("a worker")"#)));
}

#[test]
fn a_derived_statement_that_names_a_row_reads_the_columns_the_cache_describes() {
    let read: Prepared<OverrunRow> = OverrunTasks.prepared();
    let shown = Spelled::of(&read);
    assert!(shown.0.contains("SELECT"));
    assert!(shown.0.contains("arguments: []"));
}

#[test]
fn a_spelled_column_is_stored_as_its_spelling_and_read_back_from_it() {
    assert_eq!(Turn::Mine.argument(), Argument::Text(String::from("Mine")));
    assert!(Turn::from_raw(String::from("Mine")).is_ok_and(|read| read == Turn::Mine));
    assert!(Turn::from_raw(String::from("Nobody's")).is_err());
}

#[test]
fn a_derived_columns_row_reads_back_from_the_raw_columns_the_store_stored() {
    let read = Spelled::read(Said::new("a worker"));
    let refused = Spelled::read(Said::new(""));
    assert!(read.is_ok_and(|task| task.0 == "a worker"));
    assert!(refused.is_err());
}
