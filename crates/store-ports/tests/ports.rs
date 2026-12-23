use std::mem;

use file_ports::Text;
use newtype::Checked;
use newtype_derive::{Deserialize, Newtype, Spelled};
use number_ports::{Count, Ordinal};
use store_ports::{
    Cause, Column, ColumnFailure, Columns, Execute, Fetches, Integer, Prepared, Query, Raw, Sql, Statement,
    StoreFailure, Value, Values, Written,
};
use toml_derive::Configured;
use toml_ports::{Configured, Unread};

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("held.toml")]
struct Said {
    name: Name,
    tally: Tally,
    slots: Slots,
    area: Text,
    spare: Name,
}

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Name(Text);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Tally(Count);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Slots(Ordinal);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
struct Area(Text);

#[derive(Spelled, strum::Display, strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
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
    #[error(transparent)]
    Config(#[from] Unread),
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

#[derive(Debug)]
struct Alike(Sql, Held);

impl Statement for Alike {
    type Row = Held;

    fn prepared(&self) -> Prepared<Held> {
        Prepared::read(self.0, self.1.arguments(), Held::decoded)
    }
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
    arguments: Vec<Value>,
}

impl Checked for Area {
    type Error = Unareaed;

    fn checked(inner: Self::Inner) -> Result<Area, Unareaed> {
        let lettered = inner.as_ref().chars().all(char::is_alphabetic);
        (lettered && inner != Text::default()).then_some(Area(inner)).ok_or(Unareaed)
    }
}

impl Store {
    fn holding(rows: Vec<Vec<Value>>) -> Store {
        Store { rows, asked: Vec::new() }
    }

    fn heard(&mut self, said: Asked) {
        self.asked = mem::take(&mut self.asked).into_iter().chain([said]).collect();
    }
}

impl Fetches for Store {
    fn fetched(&mut self, sql: Sql, arguments: Vec<Value>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        self.heard(Asked { sql, arguments });
        Ok(self.rows.clone())
    }
}

impl Execute for Store {
    fn executed(&mut self, sql: Sql, arguments: Vec<Value>) -> Result<Written, StoreFailure> {
        self.heard(Asked { sql, arguments });
        Ok(Written::new(Count::of([sql])))
    }
}

impl Held {
    fn said() -> Result<Held, Unheld> {
        let Said { name, tally, slots, area, spare } = Said::configured()?;
        let gate = Gate::Structural;
        Ok(Held { name, tally, slots, area: Area::try_new(area)?, gate, spare: Some(spare) })
    }

    fn decoded(values: &mut Values) -> Result<Held, ColumnFailure> {
        let raw = HeldRaw {
            name: Raw::read(values.taken()?)?,
            tally: Raw::read(values.taken()?)?,
            slots: Raw::read(values.taken()?)?,
            area: Raw::read(values.taken()?)?,
            gate: Raw::read(values.taken()?)?,
            spare: Raw::read(values.taken()?)?,
        };
        Held::from_raw(raw)
    }

    fn arguments(&self) -> Vec<Value> {
        vec![
            Column::raw(&self.name).into(),
            Column::raw(&self.tally).into(),
            Column::raw(&self.slots).into(),
            Column::raw(&self.area).into(),
            Column::raw(&self.gate).into(),
            Column::raw(&self.spare).into(),
        ]
    }
}

#[test]
fn every_column_is_bound_as_the_storage_type_its_newtype_is_stored_as() {
    let checked = || -> Result<(), Unheld> {
        let held = Held::said()?;
        let bare = Held { spare: None, ..held.clone() };
        let bound = vec![
            Value::Text(Text::from("the gate of a pull")),
            Value::Integer(Integer::new(7)),
            Value::Integer(Integer::new(3)),
            Value::Text(Text::from("architecture")),
            Value::Text(Text::from("Structural")),
            Value::Text(Text::from("a spare name")),
        ];
        let unspared: Vec<Value> = bound.iter().take(5).cloned().chain([Value::Null]).collect();
        assert_eq!(held.arguments(), bound);
        assert_eq!(bare.arguments(), unspared);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_row_of_stored_values_reads_back_as_the_row_whose_columns_wrote_them() {
    let checked = || -> Result<(), Unheld> {
        let held = Held::said()?;
        let bare = Held { spare: None, ..held.clone() };
        let mut store = Store::holding(vec![held.arguments(), bare.arguments()]);
        let mut empty = Store::holding(Vec::new());
        let select = Sql::new("SELECT name, tally, slots, area, gate, spare FROM held");
        let read = Alike(select, held.clone()).rows(&mut store);
        let none = empty.rows(Prepared::read(select, Vec::new(), Held::decoded));
        assert_eq!(read.map_err(|unread| unread.to_string()), Ok(vec![held.clone(), bare]));
        assert_eq!(store.asked, [Asked { sql: select, arguments: held.arguments() }]);
        assert_eq!(none.map_err(|unread| unread.to_string()), Ok(Vec::new()));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_stored_value_that_is_not_what_its_column_holds_is_refused_with_the_reason() {
    let checked = || -> Result<(), Unheld> {
        let sound = Held::said()?.arguments();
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
            store.rows(Prepared::read(Sql::default(), Vec::new(), Held::decoded)).map_err(|unread| unread.to_string())
        };
        let unread = |why: &str| Err(format!("a stored column does not read back as its type: {why}"));
        let text = |said: &str| Value::Text(Text::from(said));
        let number = |held: i64| Value::Integer(Integer::new(held));
        let mistyped = "a stored value is not of its column's storage type";
        let absent = "a stored column its row needs is null";
        assert_eq!(read(swapped(0, &number(1))), unread(mistyped));
        assert_eq!(read(swapped(1, &text("seven"))), unread(mistyped));
        assert_eq!([0, 1].map(|at| read(swapped(at, &Value::Null))), [absent, absent].map(unread));
        assert_eq!(read(short), unread(absent));
        let unfit = "a stored number does not fit its column's type: not a number in range";
        assert_eq!([0, -3].map(|raw| read(swapped(2, &number(raw)))), [unfit, unfit].map(unread));
        assert_eq!(read(swapped(1, &number(-1))), unread(unfit));
        assert_eq!(
            read(swapped(3, &text("not one word"))),
            unread("a stored value fails its column type's check: an area is one word of letters")
        );
        assert_eq!(
            read(swapped(4, &text("Unheard"))),
            unread("a stored spelling names nothing of its column's type: Matching variant not found")
        );
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_batch_of_writes_says_how_many_rows_the_store_changed() {
    let checked = || -> Result<(), Unheld> {
        let held = Held::said()?;
        let mut store = Store::holding(Vec::new());
        let insert =
            Sql::new("INSERT INTO held (name, tally, slots, area, gate, spare) VALUES (?1, ?2, ?3, ?4, ?5, ?6)");
        let batches = [Prepared::written(insert, held.arguments()), Prepared::written(insert, Vec::new())];
        let written = store.written(batches).map_err(|unwritten| unwritten.to_string());
        let asked = [held.arguments(), Vec::new()].map(|arguments| Asked { sql: insert, arguments });
        assert_eq!(written, Ok(Written::new(Count::new(2))));
        assert_eq!(store.asked, asked);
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
