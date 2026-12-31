use std::str::FromStr;

use newtype_derive::{Parsed, Serialize};
use store_derive::{Column, Columns, Statement};
use store_ports::{Argument, Column, Columns, Fetches, Sql, Statement, StoreFailure, Value, Values};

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

#[derive(Columns, Debug, PartialEq, Eq)]
struct ToolRow {
    message: Task,
    name: Task,
    target: Option<Task>,
}

#[derive(Statement, Debug)]
#[statement(
    r#"
SELECT
  t.message,
  t.name,
  t.target
FROM
  tool_uses t
  JOIN calls c ON c.message = t.message
WHERE
  date(c.at) = coalesce(?1, date(c.at))
"#,
    Row = ToolRow
)]
struct ToolsOn {
    day: Task,
}

#[derive(store_derive::Spelled, strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Mine,
}

#[derive(Debug)]
struct Table(Vec<Value>);

impl FromStr for Task {
    type Err = Unnamed;

    fn from_str(name: &str) -> Result<Task, Unnamed> {
        name.chars().next().map(|_first| Task(name.to_owned())).ok_or(Unnamed)
    }
}

impl Fetches for Table {
    fn fetched(&mut self, _: Sql, _: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        Ok(vec![self.0.clone()])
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
fn a_statement_reads_each_column_it_selects_into_the_field_of_its_name_and_a_null_as_nothing() {
    let [message, name, day] = ["m", "Bash", "2026-12-31"].map(|said| Task(String::from(said)));
    let mut table = Table(vec![Value::Text(message.0.clone()), Value::Text(name.0.clone()), Value::Null]);
    let read = table.rows(ToolsOn { day }.prepared());
    assert!(read.is_ok_and(|rows| rows == [ToolRow { message, name, target: None }]));
}

#[test]
fn a_spelled_column_is_stored_as_its_spelling_and_read_back_from_it() {
    let read = |said: &str| Values::from(vec![Value::Text(String::from(said))]).taken().and_then(Turn::from_raw);
    assert!(Turn::Mine.argument().is_ok_and(|bound| bound == Argument::Text(String::from("Mine"))));
    assert!(read("Mine").is_ok_and(|turn| turn == Turn::Mine));
    assert!(read("Nobody's").is_err());
}
