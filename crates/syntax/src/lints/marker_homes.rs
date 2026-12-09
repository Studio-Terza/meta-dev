use std::collections::BTreeSet;
use std::sync::Arc;

use newtype::Wrapping;
use pipeline::Gathered;

use crate::claims::{Claim, Claims, Item, Kind, Relation};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Graph, Lint, Reads};
use crate::model::{Impl, Trait};
use crate::resolved::Resolved;
use crate::source::Source;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct MarkerHomes<'file> {
    source: &'file Source,
    claims: Gathered<Claim>,
}

impl MarkerHomes<'_> {
    const FIX: &'static str = "derive it, or implement it in the crate that defines the trait";

    fn krate(&self) -> String {
        self.source.package().crate_name()
    }
}

impl Hooks for MarkerHomes<'_> {
    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        let marker = (item.actions() == 0).then(|| item.name().text());
        let krate = self.krate();
        let file = Item::file(&krate, self.source.shown());
        let declared = marker.map(|name| {
            Claim::new(file, Relation::Declares, Item::of(Kind::Trait, &krate, &[name]), item.name().line())
        });
        self.claims.gathering(Vec::from_iter(declared));
        Descent::Into
    }

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        self.claims.gathering(Vec::from_iter(Claim::implemented(item, &self.krate())));
        Descent::Into
    }
}

impl<'file> Lint<'file> for MarkerHomes<'file> {
    const HEADLINE: &'static str =
        "a trait with no fns and no consts is implemented by its derive or in the crate that defines it";

    type Fact = Findings;

    fn new(source: &'file Source) -> MarkerHomes<'file> {
        MarkerHomes { source, claims: Gathered::default() }
    }

    fn fact(self, _: &'file Source) -> Findings {
        Findings::default()
    }
}

impl<'file> Graph<'file> for MarkerHomes<'file> {
    const READS: Reads = Reads::Declarations;

    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of(self.claims.iter().cloned())
    }

    fn judged(resolved: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        MarkerHomes::judging(resolved)
    }
}

impl MarkerHomes<'_> {
    fn traits<'held>(resolved: &Resolved<'held>, relation: Relation) -> impl Iterator<Item = &'held Item> {
        let stated = resolved.stated(relation);
        stated.filter_map(move |row| resolved.item(row.object).kinded(Kind::Trait))
    }

    fn judging(resolved: &Resolved) -> Vec<Finding> {
        let markers: BTreeSet<&Item> = MarkerHomes::traits(resolved, Relation::Declares).collect();
        let named: BTreeSet<&str> = markers.iter().copied().map(Item::shown).collect();
        let implemented = resolved.stated(Relation::Implements);
        let away = implemented.filter(|row| {
            let marker = resolved.item(row.object).kinded(Kind::Trait);
            marker.is_some_and(|at| named.contains(at.shown()) && !markers.contains(at))
        });
        let found = away.map(|row| {
            let said = format_args!("impl {} by hand", resolved.item(row.object).shown());
            let found = Found::at(*row.line.inner(), said, MarkerHomes::FIX);
            found.in_file(<MarkerHomes<'_> as Lint<'_>>::HEADLINE, &resolved.filing(row.file).path)
        });
        found.collect()
    }
}
