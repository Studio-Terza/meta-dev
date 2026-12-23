use std::collections::BTreeMap;

use variant_ports::{Enumerated, Meaning};

use crate::claims::{Item, Kind, Step};
use crate::known::Known;
use crate::named::Named;

#[derive(
    strum::Display, strum::EnumMessage, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
pub enum Standard {
    #[strum(to_string = "bool", message = "primitive")]
    Flag,
    #[strum(to_string = "str", message = "primitive")]
    Str,
    #[strum(to_string = "char", message = "primitive")]
    Char,
    #[strum(to_string = "f32", message = "primitive")]
    F32,
    #[strum(to_string = "f64", message = "primitive")]
    F64,
    #[strum(to_string = "i8", message = "primitive")]
    I8,
    #[strum(to_string = "i16", message = "primitive")]
    I16,
    #[strum(to_string = "i32", message = "primitive")]
    I32,
    #[strum(to_string = "i64", message = "primitive")]
    I64,
    #[strum(to_string = "i128", message = "primitive")]
    I128,
    #[strum(to_string = "isize", message = "primitive")]
    Isize,
    #[strum(to_string = "u8", message = "primitive")]
    U8,
    #[strum(to_string = "u16", message = "primitive")]
    U16,
    #[strum(to_string = "u32", message = "primitive")]
    U32,
    #[strum(to_string = "u64", message = "primitive")]
    U64,
    #[strum(to_string = "u128", message = "primitive")]
    U128,
    #[strum(to_string = "usize", message = "primitive")]
    Usize,
    #[strum(to_string = "tuple", message = "primitive")]
    Tuple,
    #[strum(to_string = "unit", message = "primitive")]
    Unit,
    #[strum(to_string = "slice", message = "primitive")]
    Slice,
    #[strum(to_string = "array", message = "primitive")]
    Array,
    #[strum(to_string = "Box", message = "boxed")]
    Boxed,
    #[strum(to_string = "Option", message = "option")]
    Optional,
    #[strum(to_string = "Result", message = "result")]
    Outcome,
    #[strum(to_string = "Result", message = "fmt")]
    Formatted,
    #[strum(to_string = "Result", message = "io")]
    Performed,
    #[strum(to_string = "Result", message = "thread")]
    Threaded,
    #[strum(to_string = "String", message = "string")]
    Text,
    #[strum(to_string = "Vec", message = "vec")]
    List,
    #[strum(to_string = "Error", message = "error")]
    Failure,
    #[strum(to_string = "Clone", message = "clone")]
    Clone,
    #[strum(to_string = "Eq", message = "cmp")]
    Eq,
    #[strum(to_string = "Ord", message = "cmp")]
    Ord,
    #[strum(to_string = "PartialEq", message = "cmp")]
    PartialEq,
    #[strum(to_string = "PartialOrd", message = "cmp")]
    PartialOrd,
    #[strum(to_string = "Infallible", message = "convert")]
    Never,
    #[strum(to_string = "AsMut", message = "convert")]
    AsMut,
    #[strum(to_string = "AsRef", message = "convert")]
    AsRef,
    #[strum(to_string = "From", message = "convert")]
    From,
    #[strum(to_string = "Into", message = "convert")]
    Into,
    #[strum(to_string = "TryFrom", message = "convert")]
    TryFrom,
    #[strum(to_string = "TryInto", message = "convert")]
    TryInto,
    #[strum(to_string = "Default", message = "default")]
    Default,
    #[strum(to_string = "DoubleEndedIterator", message = "iter")]
    DoubleEndedIterator,
    #[strum(to_string = "ExactSizeIterator", message = "iter")]
    ExactSizeIterator,
    #[strum(to_string = "Extend", message = "iter")]
    Extend,
    #[strum(to_string = "FromIterator", message = "iter")]
    FromIterator,
    #[strum(to_string = "IntoIterator", message = "iter")]
    IntoIterator,
    #[strum(to_string = "Iterator", message = "iter")]
    Iterator,
    #[strum(to_string = "Copy", message = "marker")]
    Copy,
    #[strum(to_string = "Send", message = "marker")]
    Send,
    #[strum(to_string = "Sized", message = "marker")]
    Sized,
    #[strum(to_string = "Sync", message = "marker")]
    Sync,
    #[strum(to_string = "Unpin", message = "marker")]
    Unpin,
    #[strum(to_string = "Drop", message = "ops")]
    Drop,
    #[strum(to_string = "Fn", message = "ops")]
    Fn,
    #[strum(to_string = "FnMut", message = "ops")]
    FnMut,
    #[strum(to_string = "FnOnce", message = "ops")]
    FnOnce,
    #[strum(to_string = "Command", message = "process")]
    Process,
    #[strum(to_string = "ToOwned", message = "borrow")]
    ToOwned,
    #[strum(to_string = "ToString", message = "string")]
    ToString,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Primitive,
    Preluded,
    Imported,
}

#[derive(Clone, Debug)]
pub(crate) struct Prelude(BTreeMap<Named, Standard>);

impl Standard {
    #[must_use]
    pub fn item(self, kind: Kind) -> Item {
        Item::standard().below(kind, &[Named::told(&self.meaning()), Named::told(&self)])
    }

    #[must_use]
    pub fn seen(self) -> Seen {
        match self {
            Standard::Flag
            | Standard::Str
            | Standard::Text
            | Standard::Char
            | Standard::F32
            | Standard::F64
            | Standard::I8
            | Standard::I16
            | Standard::I32
            | Standard::I64
            | Standard::I128
            | Standard::Isize
            | Standard::U8
            | Standard::U16
            | Standard::U32
            | Standard::U64
            | Standard::U128
            | Standard::Usize => Seen::Primitive,
            Standard::Formatted
            | Standard::Performed
            | Standard::Threaded
            | Standard::Failure
            | Standard::Never
            | Standard::Process => Seen::Imported,
            _preluded => Seen::Preluded,
        }
    }
}

impl Prelude {
    pub(crate) fn read() -> Prelude {
        let seen = Standard::every().into_iter().filter(|known| known.seen() != Seen::Imported);
        Prelude(seen.map(|known| (Named::told(&known), known)).collect())
    }

    pub(crate) fn item(&self, kind: Kind, krate: &Named, names: &[Named]) -> Item {
        let foreign = || match krate.known() {
            Some(Known::Alloc | Known::Core | Known::Std) => Item::standard(),
            _other => Item::krate(krate.clone()),
        };
        let known = self.0.get(krate).copied();
        match (names.split_last(), kind) {
            (None, Kind::Type | Kind::Trait) => {
                known.map_or_else(|| Item::preluded(Step::of(kind, krate)), |held| held.item(kind))
            }
            (Some((last, _above)), _) => {
                let primitive = known.filter(|held| held.seen() == Seen::Primitive);
                primitive.map_or_else(
                    || foreign().below(kind, names),
                    |held| held.item(Kind::Type).stepping([Step::of(kind, last)]),
                )
            }
            (None, _) => foreign().below(kind, names),
        }
    }
}
