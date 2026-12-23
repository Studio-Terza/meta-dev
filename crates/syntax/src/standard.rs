use std::collections::BTreeMap;

use invariants::Ignoring;
use variant_ports::Enumerated;

use crate::claims::{Item, Kind, Step};
use crate::ignored::Ignored;
use crate::named::Named;
use crate::spelling::Spelling;

#[derive(strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Standard {
    #[strum(serialize = "primitive::bool")]
    Flag,
    #[strum(serialize = "primitive::str")]
    Str,
    #[strum(serialize = "primitive::char")]
    Char,
    #[strum(serialize = "primitive::f32")]
    F32,
    #[strum(serialize = "primitive::f64")]
    F64,
    #[strum(serialize = "primitive::i8")]
    I8,
    #[strum(serialize = "primitive::i16")]
    I16,
    #[strum(serialize = "primitive::i32")]
    I32,
    #[strum(serialize = "primitive::i64")]
    I64,
    #[strum(serialize = "primitive::i128")]
    I128,
    #[strum(serialize = "primitive::isize")]
    Isize,
    #[strum(serialize = "primitive::u8")]
    U8,
    #[strum(serialize = "primitive::u16")]
    U16,
    #[strum(serialize = "primitive::u32")]
    U32,
    #[strum(serialize = "primitive::u64")]
    U64,
    #[strum(serialize = "primitive::u128")]
    U128,
    #[strum(serialize = "primitive::usize")]
    Usize,
    #[strum(serialize = "primitive::tuple")]
    Tuple,
    #[strum(serialize = "primitive::unit")]
    Unit,
    #[strum(serialize = "primitive::slice")]
    Slice,
    #[strum(serialize = "primitive::array")]
    Array,
    #[strum(serialize = "boxed::Box")]
    Boxed,
    #[strum(serialize = "option::Option")]
    Optional,
    #[strum(serialize = "result::Result")]
    Outcome,
    #[strum(serialize = "fmt::Result")]
    Formatted,
    #[strum(serialize = "io::Result")]
    Performed,
    #[strum(serialize = "thread::Result")]
    Threaded,
    #[strum(serialize = "string::String")]
    Text,
    #[strum(serialize = "vec::Vec")]
    List,
    #[strum(serialize = "error::Error")]
    Failure,
    #[strum(serialize = "clone::Clone")]
    Clone,
    #[strum(serialize = "cmp::Eq")]
    Eq,
    #[strum(serialize = "cmp::Ord")]
    Ord,
    #[strum(serialize = "cmp::PartialEq")]
    PartialEq,
    #[strum(serialize = "cmp::PartialOrd")]
    PartialOrd,
    #[strum(serialize = "convert::Infallible")]
    Never,
    #[strum(serialize = "convert::AsMut")]
    AsMut,
    #[strum(serialize = "convert::AsRef")]
    AsRef,
    #[strum(serialize = "convert::From")]
    From,
    #[strum(serialize = "convert::Into")]
    Into,
    #[strum(serialize = "convert::TryFrom")]
    TryFrom,
    #[strum(serialize = "convert::TryInto")]
    TryInto,
    #[strum(serialize = "default::Default")]
    Default,
    #[strum(serialize = "iter::DoubleEndedIterator")]
    DoubleEndedIterator,
    #[strum(serialize = "iter::ExactSizeIterator")]
    ExactSizeIterator,
    #[strum(serialize = "iter::Extend")]
    Extend,
    #[strum(serialize = "iter::FromIterator")]
    FromIterator,
    #[strum(serialize = "iter::IntoIterator")]
    IntoIterator,
    #[strum(serialize = "iter::Iterator")]
    Iterator,
    #[strum(serialize = "marker::Copy")]
    Copy,
    #[strum(serialize = "marker::Send")]
    Send,
    #[strum(serialize = "marker::Sized")]
    Sized,
    #[strum(serialize = "marker::Sync")]
    Sync,
    #[strum(serialize = "marker::Unpin")]
    Unpin,
    #[strum(serialize = "ops::Drop")]
    Drop,
    #[strum(serialize = "ops::Fn")]
    Fn,
    #[strum(serialize = "ops::FnMut")]
    FnMut,
    #[strum(serialize = "ops::FnOnce")]
    FnOnce,
    #[strum(serialize = "borrow::ToOwned")]
    ToOwned,
    #[strum(serialize = "string::ToString")]
    ToString,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seen {
    Primitive,
    Preluded,
    Imported,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
enum Library {
    Alloc,
    Core,
    Std,
}

#[derive(Clone, Debug)]
pub(crate) struct Prelude(BTreeMap<Named, Standard>);

impl Standard {
    fn path(self) -> Vec<Named> {
        let spelled = <&str>::from(self).parse::<Spelling>().ignoring(Ignored::Unparsed);
        spelled.map_or_default(|spelling| spelling.names)
    }

    pub(crate) fn item(self, kind: Kind) -> Item {
        Item::standard().below(kind, &self.path())
    }

    pub(crate) fn seen(self) -> Seen {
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
            Standard::Formatted | Standard::Performed | Standard::Threaded | Standard::Failure | Standard::Never => {
                Seen::Imported
            }
            _preluded => Seen::Preluded,
        }
    }
}

impl Prelude {
    pub(crate) fn read() -> Prelude {
        let seen = Standard::every().into_iter().filter(|known| known.seen() != Seen::Imported);
        Prelude(seen.filter_map(|known| Some((known.path().last()?.clone(), known))).collect())
    }

    pub(crate) fn item(&self, kind: Kind, krate: &Named, names: &[Named]) -> Item {
        let library: Option<Library> = krate.as_ref().parse().ignoring(Ignored::Unknown);
        let foreign = || library.map_or_else(|| Item::krate(krate), |_std| Item::standard());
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
