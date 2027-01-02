use newtype_derive::{Deserialize, Serialize};
use store_derive::{Column, Columns, Statement};
use store_ports::{Argument, Columns, Fetches, Sql, Statement, StoreFailure, Value, Values};

#[derive(Deserialize, Column, Serialize, Clone, Debug, PartialEq, Eq)]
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
struct ParentRow {
    session: Task,
    parent: Option<Turn>,
}

#[derive(Statement, Debug)]
#[statement(
    r#"
SELECT
  session,
  parent
FROM
  messages
WHERE
  uuid = ?1
"#,
    Row = ParentRow
)]
struct ParentOf {
    uuid: Task,
}

#[derive(store_derive::Spelled, strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Mine,
}

#[derive(Debug)]
struct Table(Vec<Value>);

impl Fetches for Table {
    fn fetched(&mut self, _: Sql, _: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        Ok(vec![self.0.clone()])
    }
}

#[test]
fn a_row_reads_back_from_the_columns_its_statement_binds() -> Result<(), StoreFailure> {
    let session = Values::from(vec![Value::Text(String::from("a worker"))]).taken()?;
    let bound = format!("{:?}", CursorRow::from_raw(CursorRowRaw { session })?.prepared()?);
    assert!(bound.contains("OR IGNORE INTO cursors (session)") && bound.contains(r#"Text("a worker")"#));
    Ok(())
}

#[test]
fn a_statement_reads_each_column_it_selects_into_the_field_of_its_name_and_a_null_as_nothing()
-> Result<(), StoreFailure> {
    let [session, uuid] = ["s", "u"].map(|said| Task(String::from(said)));
    let read = Table(vec![Value::Text(session.0.clone()), Value::Null]).rows(ParentOf { uuid }.prepared()?)?;
    assert_eq!(read, [ParentRow { session, parent: None }]);
    Ok(())
}
