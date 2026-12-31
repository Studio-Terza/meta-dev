use std::collections::BTreeSet;
use std::fmt;

use rustdoc_types::{Impl, Item, ItemEnum, ItemSummary, MacroKind, Type};

use crate::scope::Scope;
use crate::{Documented, Place};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stray {
    at: Place,
    kind: Strayed,
}

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Strayed {
    #[strum(serialize = "a proc macro that is no derive; every one of ours derives a trait")]
    Underived,
    #[strum(serialize = "a Measure joined by hand; declare the type in pipeline::measured!")]
    Measured,
}

impl Documented {
    const MEASURE: &'static str = "Measure";
    const OWN: u32 = 0;

    #[must_use]
    pub fn strays(&self) -> BTreeSet<Stray> {
        let strayed = self.doc.index.values().filter_map(|item| {
            let kind = match &item.inner {
                ItemEnum::ProcMacro(made) => (made.kind != MacroKind::Derive).then_some(Strayed::Underived),
                ItemEnum::Impl(written) => self.measured(item, written),
                _ => None,
            };
            Some(Stray { at: Scope::place(item), kind: kind? })
        });
        strayed.collect()
    }

    fn measured(&self, item: &Item, written: &Impl) -> Option<Strayed> {
        let foreign = |named: &&ItemSummary| named.crate_id != Documented::OWN;
        let worn = self.doc.paths.get(&written.trait_.as_ref()?.id).filter(foreign)?;
        let bearer = match &written.for_ {
            Type::ResolvedPath(path) => self.doc.index.get(&path.id),
            _ => None,
        };
        let generated = bearer.is_some_and(|own| own.span == item.span);
        (worn.path.last()? == Documented::MEASURE && !generated).then_some(Strayed::Measured)
    }
}

impl fmt::Display for Stray {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}: {}", self.at, self.kind)
    }
}
