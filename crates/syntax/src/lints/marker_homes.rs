use std::collections::BTreeSet;
use std::sync::Arc;

use pipeline::Gathered;

use crate::afforded::Afforded;
use crate::claims::{Anchor, Claim, Claims, Item, Kind, Relation, Written};
use crate::finding::Finding;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::{Graph, Lint};
use crate::model::{Attribute, Impl, Macro, Trait};
use crate::resolved::Resolved;
use crate::source::Source;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct MarkerHomes<'file> {
    source: &'file Source,
    claims: Gathered<Claim>,
}

#[derive(Debug)]
struct Homed<'held> {
    markers: BTreeSet<&'held Item>,
    derives: BTreeSet<&'held str>,
}

impl MarkerHomes<'_> {
    const FIX: &'static str = "derive it, or implement it in the crate that defines the trait";

    fn krate(&self) -> String {
        self.source.package().crate_name()
    }

    fn filed(&self) -> Item {
        Item::file(&self.krate(), self.source.shown())
    }
}

impl Hooks for MarkerHomes<'_> {
    const READS: Nodes = Nodes::of(&[Node::Trait, Node::Impl, Node::Attribute, Node::Macro]);

    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        let marker = (item.actions() == 0).then(|| item.name().text());
        let krate = self.krate();
        let declared = marker.map(|name| {
            Claim::new(self.filed(), Relation::Declares, Item::of(Kind::Trait, &krate, &[name]), item.name().line())
        });
        self.claims.gathering(Vec::from_iter(declared));
        Descent::Into
    }

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let within = self.source.module().names();
        self.claims.gathering(Vec::from_iter(Claim::implemented(item, &self.krate(), within)));
        Descent::Into
    }

    fn attribute(&mut self, attribute: Attribute<'_>) -> Descent {
        let within = self.source.module().names();
        let krate = self.krate();
        let file = self.filed();
        let named = attribute.derived().into_iter().filter_map(|spelling| {
            let reached = Written::spelling(spelling.rooting, &spelling.names, within)?;
            let naming = Relation::Names(Anchor::Written(reached.writing));
            Some(Claim::new(file.clone(), naming, reached.item(Kind::Macro, &krate), spelling.line))
        });
        self.claims.gathering(named.collect());
        Descent::Into
    }

    fn macro_called(&mut self, _: Macro<'_>) -> Expanded {
        Expanded::Statements
    }
}

impl<'file> Lint<'file> for MarkerHomes<'file> {
    const HEADLINE: &'static str = "a trait a derive writes, or one with no fns and no consts, is implemented by its derive or in the crate that defines it";

    fn new(source: &'file Source) -> MarkerHomes<'file> {
        MarkerHomes { source, claims: Gathered::default() }
    }
}

impl<'file> Graph<'file> for MarkerHomes<'file> {
    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of(self.claims.iter().cloned())
    }

    fn judged(afforded: &Afforded<'_>, _: &[Arc<Package>]) -> Vec<Finding> {
        let resolved = afforded.resolved();
        let homed = Homed::of(resolved);
        let implemented = resolved.stated(Relation::Implements(Anchor::Known));
        let away = implemented.filter_map(|row| {
            let home = Item::of(Kind::Crate, &resolved.filing(row.file).krate, &[]);
            let held = homed.away(resolved.item(row.object), &home)?;
            let said = format_args!("impl {} by hand", held.shown());
            let found = row.line.found(said, MarkerHomes::FIX);
            Some(found.in_file(<MarkerHomes<'_> as Lint<'_>>::HEADLINE, &resolved.filing(row.file).path))
        });
        away.collect()
    }
}

impl<'held> Homed<'held> {
    fn of(resolved: &'held Resolved) -> Homed<'held> {
        let declared = resolved.stated(Relation::Declares);
        let named = resolved.stated(Relation::Names(Anchor::Known));
        Homed {
            markers: declared.filter_map(|row| resolved.item(row.object).kinded(Kind::Trait)).collect(),
            derives: named.filter_map(|row| resolved.item(row.object).kinded(Kind::Macro)).map(Item::shown).collect(),
        }
    }

    fn away<'row>(&self, implemented: &'row Item, home: &Item) -> Option<&'row Item> {
        let homed = implemented.kinded(Kind::Trait)?;
        let written = self.markers.contains(homed) || self.derives.contains(homed.shown());
        Some(homed).filter(|worn| written && worn.sibling(home).is_none())
    }
}
