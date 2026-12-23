use std::collections::BTreeMap;

use invariants::Ignoring;
use variant_ports::Enumerated;

use crate::claims::{Item, Kind};
use crate::ignored::Ignored;
use crate::model::{Builtin, Path};
use crate::named::Named;

#[derive(strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Standard {
    #[strum(serialize = "primitive::bool")]
    Flag,
    #[strum(serialize = "primitive::str")]
    Str,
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
enum Seen {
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
pub(crate) struct Prelude(BTreeMap<Named, Vec<Named>>);

impl Standard {
    fn path(self) -> Vec<Named> {
        Path::parsed(self.into()).unwrap_or_default()
    }

    pub(crate) fn item(self, kind: Kind) -> Item {
        Item::standard().below(kind, &self.path())
    }

    pub(crate) fn every() -> impl Iterator<Item = Standard> {
        Standard::VARIANTS.iter().copied()
    }

    fn seen(self) -> Seen {
        match self {
            Standard::Formatted | Standard::Performed | Standard::Threaded | Standard::Failure => Seen::Imported,
            _preluded => Seen::Preluded,
        }
    }
}

impl From<Builtin> for Standard {
    fn from(built: Builtin) -> Standard {
        match built {
            Builtin::Unit => Standard::Unit,
            Builtin::Tuple => Standard::Tuple,
            Builtin::Slice => Standard::Slice,
            Builtin::Array => Standard::Array,
        }
    }
}

impl Prelude {
    pub(crate) fn read() -> Prelude {
        let paths = Standard::every().filter(|known| known.seen() == Seen::Preluded).map(Standard::path);
        Prelude(paths.filter_map(|path| Some((path.last()?.clone(), path))).collect())
    }

    pub(crate) fn item(&self, kind: Kind, krate: &Named, names: &[Named]) -> Item {
        let library: Option<Library> = krate.read().parse().ignoring(Ignored::Unknown);
        let foreign = || library.map_or_else(|| Item::krate(krate.read()), |_std| Item::standard());
        let lone = names.is_empty().then_some(kind).filter(|spoken| matches!(spoken, Kind::Type | Kind::Trait));
        let known = |spoken: Kind| {
            let homed = self.0.get(krate).map(|path| Item::standard().below(spoken, path));
            homed.unwrap_or_else(|| Item::preluded(spoken, krate))
        };
        lone.map_or_else(|| foreign().below(kind, names), known)
    }
}
