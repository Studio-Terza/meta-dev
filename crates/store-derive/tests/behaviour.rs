use std::str::FromStr;

use newtype::Newtype;
use newtype_derive::{Newtype, Parsed, Serialize};
use store_derive::{Column, Columns, Statement};
use store_ports::{Argument, Column, ColumnFailure, Columns, Prepared, Statement, Value, Values};

#[derive(Debug, thiserror::Error)]
#[error("a task is named by at least one letter")]
struct Unnamed;

#[derive(Parsed, Column, Serialize, Clone, Debug, PartialEq, Eq)]
struct Task(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Shown(String);

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Said(&'static str);

#[derive(Columns, Statement, Clone, Debug, PartialEq, Eq)]
#[statement(
    r#"
INSERT
  OR IGNORE INTO cursors (session)
VALUES
  (?1)
"#
)]
struct CursorRow {
    session: Task,
}

#[derive(Statement, Debug)]
#[statement(
    r#"
SELECT
  session
FROM
  cursors
"#,
    Row = CursorRow
)]
struct CursorSessions;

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

    fn row(session: Task) -> CursorRow {
        CursorRow { session }
    }

    fn read(session: Said) -> Result<Task, ColumnFailure> {
        let raw = CursorRowRaw { session: Spelled::stored(session).taken()? };
        CursorRow::from_raw(raw).map(|row| row.session)
    }

    fn stored(said: Said) -> Values {
        Values::from(vec![Value::Text(String::from(said.0))])
    }
}

#[test]
fn a_derived_statement_spells_the_sql_it_names_and_binds_its_fields_in_order() {
    let named = "a worker".parse::<Task>();
    let prepared = named.map(|task| Spelled::of(&Spelled::row(task).prepared()));
    assert!(prepared.as_ref().is_ok_and(|shown| shown.0.contains("OR IGNORE INTO cursors (session)")));
    assert!(prepared.as_ref().is_ok_and(|shown| shown.0.contains(r#"Text("a worker")"#)));
}

#[test]
fn a_derived_statement_that_names_a_row_reads_the_columns_the_cache_describes() {
    let read: Prepared<CursorRow> = CursorSessions.prepared();
    let shown = Spelled::of(&read);
    assert!(shown.0.contains("SELECT"));
    assert!(shown.0.contains("arguments: Ok([])"));
}

#[test]
fn a_spelled_column_is_stored_as_its_spelling_and_read_back_from_it() {
    let read = |said| Spelled::stored(Said::new(said)).taken().and_then(Turn::from_raw);
    assert!(Turn::Mine.argument().is_ok_and(|bound| bound == Argument::Text(String::from("Mine"))));
    assert!(read("Mine").is_ok_and(|turn| turn == Turn::Mine));
    assert!(read("Nobody's").is_err());
}

#[test]
fn a_derived_columns_row_reads_back_from_the_raw_columns_the_store_stored() {
    let read = Spelled::read(Said::new("a worker"));
    let refused = Spelled::read(Said::new(""));
    assert!(read.is_ok_and(|task| task.0 == "a worker"));
    assert!(refused.is_err());
}
