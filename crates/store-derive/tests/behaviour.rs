use std::str::FromStr;

use newtype_derive::{Parsed, Serialize};
use store_derive::{Column, Columns, Statement};
use store_ports::{Argument, Column, Columns, Statement, Value, Values};

#[derive(Debug, thiserror::Error)]
#[error("a task is named by at least one letter")]
struct Unnamed;

#[derive(Parsed, Column, Serialize, Clone, Debug, PartialEq, Eq)]
struct Task(String);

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

#[derive(store_derive::Spelled, strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Mine,
}

impl FromStr for Task {
    type Err = Unnamed;

    fn from_str(name: &str) -> Result<Task, Unnamed> {
        name.chars().next().map(|_first| Task(name.to_owned())).ok_or(Unnamed)
    }
}

#[test]
fn a_row_reads_back_from_the_columns_its_statement_binds_and_refuses_what_they_cannot_hold() {
    let read = |said: &str| {
        let task = Values::from(vec![Value::Text(String::from(said))]).taken();
        task.and_then(|raw| CursorRow::from_raw(CursorRowRaw { session: raw }))
    };
    let bound = read("a worker").map(|row| format!("{:?}", row.prepared()));
    assert!(bound.is_ok_and(|shown| {
        shown.contains("OR IGNORE INTO cursors (session)") && shown.contains(r#"Text("a worker")"#)
    }));
    assert!(read("").is_err());
}

#[test]
fn a_spelled_column_is_stored_as_its_spelling_and_read_back_from_it() {
    let read = |said: &str| Values::from(vec![Value::Text(String::from(said))]).taken().and_then(Turn::from_raw);
    assert!(Turn::Mine.argument().is_ok_and(|bound| bound == Argument::Text(String::from("Mine"))));
    assert!(read("Mine").is_ok_and(|turn| turn == Turn::Mine));
    assert!(read("Nobody's").is_err());
}
