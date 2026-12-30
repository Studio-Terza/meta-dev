use std::marker::PhantomData;
use std::mem;
use std::num::NonZeroU32;
use std::str::FromStr;
use std::sync::{Arc, Mutex};

use file_ports::{Absent, Files, Location, LockFailure, Size};
use newtype::{Count, Newtype};
use newtype_derive::{Deserialize, Newtype, Parsed, Serialize};
use store_derive::{Column, Spelled};
use store_ports::{
    Argument, Busy, Cause, Claim, Column, ColumnFailure, Columns, Execute, Fetches, Integral, Prepared, Sql,
    StoreFailure, StoreLock, Textual, Value, Values, Write, Written,
};
use timer_ports::Milliseconds;

const SELECT: &str = "SELECT name, tally, slots, area, gate, spare FROM held";
const INSERT: &str = "INSERT INTO held (name, tally, slots, area, gate, spare) VALUES (?1, ?2, ?3, ?4, ?5, ?6)";

#[derive(Newtype, Column, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Name(String);

#[derive(Newtype, Column, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Tally(i64);

#[derive(Newtype, Column, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Slots(NonZeroU32);

#[derive(Column, Parsed, Serialize, Clone, Debug, PartialEq, Eq)]
struct Area(String);

#[derive(Column, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Spare(Tally);

#[derive(Spelled, strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Signal,
    Structural,
}

#[derive(Debug, thiserror::Error)]
#[error("an area is one word of letters")]
struct Unareaed;

#[derive(Debug, thiserror::Error)]
enum Unheld {
    #[error(transparent)]
    Column(#[from] ColumnFailure),
    #[error(transparent)]
    Area(#[from] Unareaed),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Held {
    name: Name,
    tally: Tally,
    slots: Slots,
    area: Area,
    gate: Gate,
    spare: Option<Name>,
}

#[derive(Debug)]
struct HeldRaw {
    name: <Name as Column>::Raw,
    tally: <Tally as Column>::Raw,
    slots: <Slots as Column>::Raw,
    area: <Area as Column>::Raw,
    gate: <Gate as Column>::Raw,
    spare: <Option<Name> as Column>::Raw,
}

impl Columns for Held {
    type Raw = HeldRaw;

    fn from_raw(raw: HeldRaw) -> Result<Held, ColumnFailure> {
        Ok(Held {
            name: <Name as Column>::from_raw(raw.name)?,
            tally: <Tally as Column>::from_raw(raw.tally)?,
            slots: <Slots as Column>::from_raw(raw.slots)?,
            area: <Area as Column>::from_raw(raw.area)?,
            gate: <Gate as Column>::from_raw(raw.gate)?,
            spare: <Option<Name> as Column>::from_raw(raw.spare)?,
        })
    }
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

impl FromStr for Area {
    type Err = Unareaed;

    fn from_str(text: &str) -> Result<Area, Unareaed> {
        let lettered = text.chars().all(char::is_alphabetic);
        (lettered && !text.is_empty()).then(|| Area(text.to_owned())).ok_or(Unareaed)
    }
}

impl Binding {
    fn values(arguments: Vec<Argument>) -> Vec<Value> {
        let bound = arguments.into_iter().map(|argument| match argument {
            Argument::Null => Value::Null,
            Argument::Integer(integer) => Value::Integer(integer),
            Argument::Text(text) => Value::Text(text),
        });
        bound.collect()
    }
}

impl Asked {
    fn said(sql: &'static str, arguments: Vec<Argument>) -> Asked {
        Asked { sql: Sql::new(sql), arguments }
    }
}

impl Store {
    fn holding(rows: Vec<Vec<Value>>) -> Store {
        Store { rows, asked: Vec::new() }
    }

    fn asked(&self) -> &[Asked] {
        &self.asked
    }

    fn heard(&mut self, sql: Sql, arguments: Vec<Argument>) {
        let said = Asked { sql, arguments };
        self.asked = mem::take(&mut self.asked).into_iter().chain([said]).collect();
    }
}

impl Fetches for Store {
    fn fetched(&mut self, sql: Sql, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        self.heard(sql, arguments);
        Ok(self.rows.clone())
    }
}

impl Execute for Store {
    fn executed(&mut self, sql: Sql, arguments: Vec<Argument>) -> Result<Written, StoreFailure> {
        self.heard(sql, arguments);
        Ok(Written::new(Count::ONE))
    }
}

impl Held {
    fn said() -> Result<Held, Unheld> {
        Ok(Held {
            name: Name::new(String::from("the gate of a pull")),
            tally: Tally::new(7),
            slots: Slots::new(NonZeroU32::MIN.saturating_add(2)),
            area: "architecture".parse()?,
            gate: Gate::Structural,
            spare: Some(Name::new(String::from("a spare name"))),
        })
    }

    fn decoded(values: &mut Values) -> Result<Held, ColumnFailure> {
        let raw = HeldRaw {
            name: values.taken()?,
            tally: values.taken()?,
            slots: values.taken()?,
            area: values.taken()?,
            gate: values.taken()?,
            spare: values.possible()?,
        };
        Held::from_raw(raw)
    }

    fn arguments(&self) -> Result<Vec<Argument>, ColumnFailure> {
        let columns = [
            self.name.argument(),
            self.tally.argument(),
            self.slots.argument(),
            self.area.argument(),
            self.gate.argument(),
            self.spare.argument(),
        ];
        columns.into_iter().collect()
    }
}

#[test]
fn every_column_is_bound_as_the_storage_type_its_newtype_is_stored_as() {
    let checked = || -> Result<(), Unheld> {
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
        assert_eq!(held.arguments()?, bound);
        assert_eq!(bare.arguments()?, unspared);
        assert_eq!(Binding::values(bound), Binding::values(held.arguments()?));
        assert_eq!(Count::of(["one", "two"]).argument()?, Argument::Integer(2));
        assert_eq!(Spare(Tally::new(-7)).argument()?, Argument::Integer(-7));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_row_of_stored_values_reads_back_as_the_row_whose_columns_wrote_them() {
    let checked = || -> Result<(), Unheld> {
        let held = Held::said()?;
        let bare = Held { spare: None, ..held.clone() };
        let stored = |row: &Held| row.arguments().map(Binding::values);
        let mut store = Store::holding(vec![stored(&held)?, stored(&bare)?]);
        let mut empty = Store::holding(Vec::new());
        let read = store.rows(Prepared::read(SELECT, held.arguments()?.into_iter().map(Ok), Held::decoded));
        let none = empty.rows(Prepared::read(SELECT, [], Held::decoded));
        assert_eq!(read.map_err(|unread| unread.to_string()), Ok(vec![held.clone(), bare]));
        assert_eq!(store.asked(), [Asked::said(SELECT, held.arguments()?)].as_slice());
        assert_eq!(none.map_err(|unread| unread.to_string()), Ok(Vec::new()));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_stored_value_that_is_not_what_its_column_holds_is_refused_with_the_reason() {
    let checked = || -> Result<(), Unheld> {
        let held = Held::said()?;
        let sound = Binding::values(held.arguments()?);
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
            store.rows(Prepared::read(SELECT, [], Held::decoded)).map_err(|unread| unread.to_string())
        };
        let unread = |why: &str| Err(format!("a stored column does not read back as its type: {why}"));
        let mistyped = "a stored value is not of its column's storage type";
        let absent = "a stored column its row needs is null";
        assert_eq!(read(swapped(0, &Value::Integer(1))), unread(mistyped));
        assert_eq!(read(swapped(1, &Value::Text(String::from("seven")))), unread(mistyped));
        assert_eq!(read(swapped(0, &Value::Null)), unread(absent));
        assert_eq!(read(short), unread(absent));
        assert_eq!(
            read(swapped(2, &Value::Integer(0))),
            unread("a stored value fails its column type's check: invalid value: integer `0`, expected a nonzero u32")
        );
        assert_eq!(
            read(swapped(2, &Value::Integer(-3))),
            unread("a stored value fails its column type's check: invalid value: integer `-3`, expected a nonzero u32")
        );
        assert_eq!(
            read(swapped(3, &Value::Text(String::from("not one word")))),
            unread("a stored value fails its column type's check: an area is one word of letters")
        );
        assert_eq!(
            read(swapped(4, &Value::Text(String::from("Unheard")))),
            unread("a stored spelling names nothing of its column's type: Unheard")
        );
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_column_that_may_be_null_reads_the_number_it_holds_or_nothing() {
    let read = |stored: Value| {
        let held = Values::from(vec![stored]).possible().and_then(Option::<Spare>::from_raw);
        held.map_err(|unread| unread.to_string())
    };
    assert_eq!([Value::Integer(7), Value::Null].map(read), [Ok(Some(Spare(Tally::new(7)))), Ok(None)]);
}

#[test]
fn a_count_a_size_and_a_time_read_back_as_the_ones_that_were_stored() {
    let checked = || -> Result<(), ColumnFailure> {
        let stored = |integer: i64| Values::from(vec![Value::Integer(integer)]).possible();
        assert_eq!(Option::<Count>::from_raw(stored(2)?)?, Some(Count::of(["one", "two"])));
        assert_eq!(Option::<Size>::from_raw(stored(494)?)?, Some(Size::new(494)));
        assert_eq!(Option::<Milliseconds>::from_raw(stored(1500)?)?.argument()?, Argument::Integer(1500));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[derive(Debug)]
struct Filling<Described, Field> {
    described: PhantomData<Described>,
    field: PhantomData<Field>,
}

#[derive(Debug, PartialEq, Eq)]
enum Compiles {
    Accepted,
    Refused,
}

trait Unconverted {
    const COMPILES: Compiles = Compiles::Refused;
}

impl<Described, Field> Unconverted for Filling<Described, Field> {}

impl<Described: Into<Field>, Field> Filling<Described, Field> {
    const COMPILES: Compiles = Compiles::Accepted;
}

#[test]
fn a_query_compiles_only_where_each_described_column_becomes_its_fields_raw_type() {
    let accepted = [
        Filling::<Integral, <Tally as Column>::Raw>::COMPILES,
        Filling::<Integral, <Option<Spare> as Column>::Raw>::COMPILES,
        Filling::<Option<Textual>, <Option<Name> as Column>::Raw>::COMPILES,
        Filling::<Textual, <Gate as Column>::Raw>::COMPILES,
    ];
    let refused = [
        Filling::<Integral, <Name as Column>::Raw>::COMPILES,
        Filling::<Textual, <Slots as Column>::Raw>::COMPILES,
        Filling::<Integral, <Gate as Column>::Raw>::COMPILES,
        Filling::<Option<Integral>, <Tally as Column>::Raw>::COMPILES,
        Filling::<Option<Integral>, <Option<Name> as Column>::Raw>::COMPILES,
    ];
    assert_eq!(accepted, [const { Compiles::Accepted }; 4]);
    assert_eq!(refused, [const { Compiles::Refused }; 5]);
}

#[test]
fn a_batch_of_writes_says_how_many_rows_the_store_changed() {
    let checked = || -> Result<(), Unheld> {
        let held = Held::said()?;
        let mut store = Store::holding(Vec::new());
        let batches =
            [held.arguments()?, Vec::new()].map(|row| Write::new(Prepared::written(INSERT, row.into_iter().map(Ok))));
        let written = store.written(batches).map_err(|unwritten| unwritten.to_string());
        let asked = [Asked::said(INSERT, held.arguments()?), Asked::said(INSERT, Vec::new())];
        assert_eq!(written, Written::changed(2).map_err(|refused| refused.to_string()));
        assert_eq!(store.asked(), asked.as_slice());
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_failure_the_store_told_is_shown_as_the_store_told_it() {
    let told = Cause::told(&Unareaed);
    let failure = StoreFailure::Statement(Cause::told(&Unareaed));
    assert_eq!(told.to_string(), "an area is one word of letters");
    assert_eq!(failure.to_string(), "a store statement failed: an area is one word of letters");
}

#[test]
fn an_in_memory_store_is_claimed_by_one_holder_at_a_time() {
    let claim = Arc::new(Mutex::new(Claim::Free));
    let held = StoreLock::claimed(&claim).map_err(|busy| busy.to_string());
    let again = StoreLock::claimed(&claim).map_err(|busy| busy.to_string());
    assert!(held.is_ok());
    assert_eq!(
        again.map(|_taken| ()),
        Err(String::from("the in-memory store is locked by another holder; end that hold first"))
    );
}

#[test]
fn a_store_lock_file_another_ingest_holds_or_cannot_open_says_which() {
    let lock = Location::from("store.lock");
    let taken = StoreLock::filed(lock.clone(), |_path| Err(LockFailure::Taken));
    let unopened = StoreLock::filed(lock, |path| Absent.lock(path));
    let said = |opened: Result<StoreLock, Busy>| opened.map(|_held| ()).map_err(|busy| busy.to_string());
    assert_eq!(
        said(taken),
        Err(String::from(
            "the store lock Location(\"store.lock\") is held by another ingest; wait for it to finish, then run again"
        ))
    );
    assert!(said(unopened).is_err());
}
