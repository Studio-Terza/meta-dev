use std::mem;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use file_ports::{Absent, Files, Location, LockFailure};
use newtype::{Checked, Newtype, Spelled};
use store_ports::{
    Argument, Bind, Busy, Cause, Claim, Column, ColumnFailure, Columns, Execute, Fetches, FromValue, IntoArgument,
    Prepared, StoreFailure, StoreLock, Value, Values, Written,
};
use test_failure::{Failed, Passed};

const SELECT: &str = "SELECT name, tally, slots, area, gate, spare FROM held";
const INSERT: &str = "INSERT INTO held (name, tally, slots, area, gate, spare) VALUES (?1, ?2, ?3, ?4, ?5, ?6)";

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Sql(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Name(String);

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Tally(i64);

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Slots(std::num::NonZeroU32);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
struct Area(String);

#[derive(Spelled, strum::Display, strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Signal,
    Structural,
}

#[derive(Debug, thiserror::Error)]
#[error("an area is one word of letters")]
struct Unareaed;

#[derive(Columns, Clone, Debug, PartialEq, Eq)]
struct Held {
    name: Name,
    tally: Tally,
    slots: Slots,
    area: Area,
    gate: Gate,
    spare: Option<Name>,
}

#[derive(Debug)]
struct Store {
    rows: Vec<Vec<Value>>,
    asked: Vec<Asked>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    sql: Sql,
    arguments: Vec<Argument>,
}

#[derive(Debug)]
struct Binding;

impl Checked for Area {
    type Error = Unareaed;

    fn checked(inner: &String) -> Result<&String, Unareaed> {
        let lettered = inner.chars().all(char::is_alphabetic);
        (lettered && !inner.is_empty()).then_some(inner).ok_or(Unareaed)
    }
}

impl Bind for Binding {
    type Bound = Value;

    fn null() -> Value {
        Value::Null
    }

    fn integer(integer: i64) -> Value {
        Value::Integer(integer)
    }

    fn text(text: String) -> Value {
        Value::Text(text)
    }
}

impl Binding {
    fn values(arguments: Vec<Argument>) -> Vec<Value> {
        arguments.into_iter().map(Argument::bound::<Binding>).collect()
    }
}

impl Asked {
    fn said(sql: &str, arguments: Vec<Argument>) -> Asked {
        Asked { sql: Sql::new(sql.to_owned()), arguments }
    }
}

impl Store {
    fn holding(rows: Vec<Vec<Value>>) -> Store {
        Store { rows, asked: Vec::new() }
    }

    fn asked(&self) -> &[Asked] {
        &self.asked
    }

    fn heard(&mut self, sql: &'static str, arguments: Vec<Argument>) {
        let said = Asked::said(sql, arguments);
        self.asked = mem::take(&mut self.asked).into_iter().chain([said]).collect();
    }
}

impl Fetches for Store {
    fn fetched(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        self.heard(sql, arguments);
        Ok(self.rows.clone())
    }
}

impl Execute for Store {
    fn executed(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<Written, StoreFailure> {
        self.heard(sql, arguments);
        Ok(Written::new(1))
    }
}

impl Held {
    fn said() -> Result<Held, Failed> {
        Ok(Held {
            name: Name::new(String::from("the gate of a pull")),
            tally: Tally::new(7),
            slots: Slots::from_raw(3)?,
            area: Area::try_new(String::from("architecture"))?,
            gate: Gate::Structural,
            spare: Some(Name::new(String::from("a spare name"))),
        })
    }

    fn decoded(values: &mut Values) -> Result<Held, ColumnFailure> {
        let raw = HeldRaw {
            name: String::from_value(values.taken()?)?,
            tally: i64::from_value(values.taken()?)?,
            slots: i64::from_value(values.taken()?)?,
            area: String::from_value(values.taken()?)?,
            gate: String::from_value(values.taken()?)?,
            spare: Option::from_value(values.taken()?)?,
        };
        Held::from_raw(raw)
    }

    fn arguments(&self) -> Vec<Argument> {
        vec![
            Column::raw(&self.name).into_argument(),
            Column::raw(&self.tally).into_argument(),
            Column::raw(&self.slots).into_argument(),
            Column::raw(&self.area).into_argument(),
            Column::raw(&self.gate).into_argument(),
            Column::raw(&self.spare).into_argument(),
        ]
    }
}

#[test]
fn every_column_is_bound_as_the_storage_type_its_newtype_is_stored_as() -> Result<ExitCode, Failed> {
    let held = Held::said()?;
    let bare = Held { spare: None, ..held.clone() };
    let bound = vec![
        Argument::Text(String::from("the gate of a pull")),
        Argument::Integer(7),
        Argument::Integer(3),
        Argument::Text(String::from("architecture")),
        Argument::Text(String::from("Structural")),
        Argument::Text(String::from("a spare name")),
    ];
    let unspared: Vec<Argument> = bound.iter().take(5).cloned().chain([Argument::Null]).collect::<Vec<Argument>>();
    Passed::all([
        Passed::equal(&held.arguments(), &bound),
        Passed::equal(&bare.arguments(), &unspared),
        Passed::equal(&Binding::values(bound), &Binding::values(held.arguments())),
    ])
}

#[test]
fn a_row_of_stored_values_reads_back_as_the_row_whose_columns_wrote_them() -> Result<ExitCode, Failed> {
    let held = Held::said()?;
    let bare = Held { spare: None, ..held.clone() };
    let stored = |row: &Held| Binding::values(row.arguments());
    let mut store = Store::holding(vec![stored(&held), stored(&bare)]);
    let mut empty = Store::holding(Vec::new());
    let read = store.rows(Prepared::read(SELECT, held.arguments(), Held::decoded));
    let none = empty.rows(Prepared::read(SELECT, Vec::new(), Held::decoded));
    Passed::all([
        Passed::equal(&read.map_err(|unread| unread.to_string()), &Ok(vec![held.clone(), bare])),
        Passed::equal(store.asked(), [Asked::said(SELECT, held.arguments())].as_slice()),
        Passed::equal(&none.map_err(|unread| unread.to_string()), &Ok(Vec::new())),
    ])
}

#[test]
fn a_stored_value_that_is_not_what_its_column_holds_is_refused_with_the_reason() -> Result<ExitCode, Failed> {
    let held = Held::said()?;
    let sound = Binding::values(held.arguments());
    let swapped = |at: usize, value: &Value| -> Vec<Vec<Value>> {
        let row: Vec<Value> = sound
            .iter()
            .enumerate()
            .map(|(index, stored)| if index == at { value.clone() } else { stored.clone() })
            .collect();
        vec![row]
    };
    let short = vec![sound.iter().take(3).cloned().collect::<Vec<Value>>()];
    let read = |stored: Vec<Vec<Value>>| {
        let mut store = Store::holding(stored);
        store.rows(Prepared::read(SELECT, Vec::new(), Held::decoded)).map_err(|unread| unread.to_string())
    };
    let unread = |why: &str| Err(format!("a stored column does not read back as its type: {why}"));
    let mistyped = "a stored value is not of its column's storage type";
    let absent = "a stored column its row needs is null";
    Passed::all([
        Passed::equal(&read(swapped(0, &Value::Integer(1))), &unread(mistyped)),
        Passed::equal(&read(swapped(1, &Value::Text(String::from("seven")))), &unread(mistyped)),
        Passed::equal(&read(swapped(0, &Value::Null)), &unread(absent)),
        Passed::equal(&read(short), &unread(absent)),
        Passed::equal(
            &read(swapped(2, &Value::Integer(0))),
            &unread("a stored number does not fit its column's type: number would be zero for non-zero type"),
        ),
        Passed::equal(
            &read(swapped(2, &Value::Integer(-3))),
            &unread("a stored number does not fit its column's type: number too small to fit in target type"),
        ),
        Passed::equal(
            &read(swapped(3, &Value::Text(String::from("not one word")))),
            &unread("a stored value fails its column type's check: an area is one word of letters"),
        ),
        Passed::equal(
            &read(swapped(4, &Value::Text(String::from("Unheard")))),
            &unread("a stored spelling names nothing of its column's type: Matching variant not found"),
        ),
    ])
}

#[test]
fn a_batch_of_writes_says_how_many_rows_the_store_changed() -> Result<ExitCode, Failed> {
    let held = Held::said()?;
    let mut store = Store::holding(Vec::new());
    let batches = [Prepared::written(INSERT, held.arguments()), Prepared::written(INSERT, Vec::new())];
    let written = store.written(batches).map_err(|unwritten| unwritten.to_string());
    let asked = [Asked::said(INSERT, held.arguments()), Asked::said(INSERT, Vec::new())];
    Passed::all([Passed::equal(&written, &Ok(Written::new(2))), Passed::equal(store.asked(), asked.as_slice())])
}

#[test]
fn a_failure_the_store_told_is_shown_as_the_store_told_it() -> Result<ExitCode, Failed> {
    let told = Cause::told(&Unareaed);
    let failure = StoreFailure::Statement(Cause::told(&Unareaed));
    Passed::all([
        Passed::equal(&told.to_string(), &String::from("an area is one word of letters")),
        Passed::equal(&failure.to_string(), &String::from("a store statement failed: an area is one word of letters")),
    ])
}

#[test]
fn an_in_memory_store_is_claimed_by_one_holder_at_a_time() -> Result<ExitCode, Failed> {
    let claim = Arc::new(Mutex::new(Claim::Free));
    let held = StoreLock::claimed(&claim).map_err(|busy| busy.to_string());
    let again = StoreLock::claimed(&claim).map_err(|busy| busy.to_string());
    Passed::all([
        Passed::equal(&held.is_ok(), &true),
        Passed::equal(
            &again.map(|_taken| ()),
            &Err(String::from("the in-memory store is locked by another holder; end that hold first")),
        ),
    ])
}

#[test]
fn a_store_lock_file_another_ingest_holds_or_cannot_open_says_which() -> Result<ExitCode, Failed> {
    let lock = Location::from("store.lock");
    let taken = StoreLock::filed(lock.clone(), |_path| Err(LockFailure::Taken));
    let unopened = StoreLock::filed(lock, |path| Absent.lock(path));
    let said = |opened: Result<StoreLock, Busy>| opened.map(|_held| ()).map_err(|busy| busy.to_string());
    Passed::all([
        Passed::equal(
            &said(taken),
            &Err(String::from(
                "the store lock Location(\"store.lock\") is held by another ingest; wait for it to finish, then run again",
            )),
        ),
        Passed::equal(&said(unopened).is_err(), &true),
    ])
}
