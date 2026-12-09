use std::collections::BTreeSet;
use std::sync::Arc;

use newtype::Wrapping;
use pipeline::Gathered;

use crate::claims::{Claim, Claimed, Claims, Filed, Item, Kind, Relation};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::Lint;
use crate::model::{Impl, Trait};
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

    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of(self.claims.iter().cloned())
    }

    fn judged(claimed: &Claimed, _: &[Arc<Package>]) -> Vec<Finding> {
        MarkerHomes::judging(claimed)
    }
}

impl MarkerHomes<'_> {
    fn traits(filed: &Filed<'_>, relation: Relation) -> Vec<Item> {
        let stated = filed.claims.stated(relation);
        stated.filter_map(|claim| claim.object.kinded(Kind::Trait)).cloned().collect()
    }

    fn judging(claimed: &Claimed) -> Vec<Finding> {
        let declared = claimed.files().flat_map(|filed| MarkerHomes::traits(&filed, Relation::Declares));
        let markers: BTreeSet<Item> = declared.collect();
        let named: BTreeSet<&str> = markers.iter().map(Item::shown).collect();
        let found = claimed.files().flat_map(|filed| {
            let shown = filed.shown();
            let implemented = filed.claims.stated(Relation::Implements);
            let away = implemented.filter(|claim| {
                let marker = claim.object.kinded(Kind::Trait);
                marker.is_some_and(|at| named.contains(at.shown()) && !markers.contains(at))
            });
            away.map(|claim| {
                Found::at(*claim.line.inner(), format_args!("impl {} by hand", claim.object.shown()), MarkerHomes::FIX)
                    .in_file(<MarkerHomes<'_> as Lint<'_>>::HEADLINE, &shown)
            })
            .collect::<Vec<Finding>>()
        });
        found.collect()
    }
}
