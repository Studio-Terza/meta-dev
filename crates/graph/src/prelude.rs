use std::collections::BTreeMap;

use claims::{Item, Kind, Known, Named, Seen, Standard, Step};
use variant_ports::Enumerated;

#[derive(Clone, Debug)]
pub(crate) struct Prelude(BTreeMap<Named, Standard>);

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
