use std::collections::BTreeSet;
use std::sync::Arc;

use pipeline::Gathered;

use crate::claims::{Anchor, Claim, Claims, Item, Kind, Relation};
use crate::finding::Finding;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::lint::{Graph, Lint};
use crate::model::{Attribute, Impl, Macro, Module, Path, Trait};
use crate::named::Named;
use crate::resolved::Resolved;
use crate::source::{Opened, Source};
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct MarkerHomes<'file> {
    source: &'file Source,
    opened: Opened<'file>,
    claims: Gathered<Claim>,
}

#[derive(Debug)]
struct Homed<'held> {
    markers: BTreeSet<&'held Item>,
    derives: BTreeSet<&'held str>,
}

impl MarkerHomes<'_> {
    const FIX: &'static str = "derive it, or implement it in the crate that defines the trait";

    fn implemented(&self, item: Impl<'_>) -> Option<Claim> {
        let path = item.implemented()?;
        let reached = self.opened.spelling(path.rooting(), &path.spelled())?;
        let opening = item.attributes().iter().next().map_or(item.line(), Attribute::line);
        let bare = item.ty().bare();
        let spelled = bare.path().map_or_else(|| vec![Named::from(bare.tokens().text().as_str())], Path::spelled);
        let implements = Relation::Implements(Anchor::Written(reached.writing));
        let worn = self.source.item(Kind::Trait, &reached.names);
        Some(Claim::new(self.opened.item(Kind::Type, &spelled), implements, worn, opening))
    }
}

impl Hooks for MarkerHomes<'_> {
    const READS: Nodes = Nodes::of(&[Node::Module, Node::Trait, Node::Impl, Node::Attribute, Node::Macro]);

    fn module(&mut self, module: Module<'_>) -> Descent {
        self.opened.entered(module);
        Descent::Into
    }

    fn left_module(&mut self, _: Module<'_>) {
        self.opened.left();
    }

    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        let marker = (item.actions() == 0).then(|| self.source.item(Kind::Trait, &[item.name().text()]));
        let declared = marker.map(|named| self.source.states(Relation::Declares, named, item.name().line()));
        self.claims.gathering(Vec::from_iter(declared));
        Descent::Into
    }

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        self.claims.gathering(Vec::from_iter(self.implemented(item)));
        Descent::Into
    }

    fn attribute(&mut self, attribute: Attribute<'_>) -> Descent {
        let named = attribute.derived().into_iter().filter_map(|spelling| {
            let reached = self.opened.spelling(spelling.rooting, &spelling.names)?;
            let naming = Relation::Names(Anchor::Written(reached.writing));
            Some(self.source.states(naming, self.source.item(Kind::Macro, &reached.names), spelling.line))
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
        MarkerHomes { source, opened: source.opened(), claims: Gathered::default() }
    }
}

impl<'file> Graph<'file> for MarkerHomes<'file> {
    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of(self.claims.iter().cloned())
    }

    fn judged(resolved: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        let homed = Homed::of(resolved);
        let implemented = resolved.stated(Relation::Implements(Anchor::Known));
        let away = implemented.filter_map(|row| {
            let held = homed.away(resolved.item(row.object), &resolved.filing(row.file).krate)?;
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
