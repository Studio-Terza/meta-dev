use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use syn::spanned::Spanned;
use syn::{ItemImpl, ItemTrait, TraitItem};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Homed {
    package: String,
    name: String,
}

#[derive(Debug)]
pub(crate) enum HomeFact {
    Marker(Homed),
    Implemented { at: Homed, path: Arc<Path>, line: usize },
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct HomeFacts(Vec<HomeFact>);
}

#[derive(Debug)]
pub(crate) struct MarkerHomes<'file> {
    source: &'file Source,
    facts: Vec<HomeFact>,
}

impl MarkerHomes<'_> {
    const FIX: &'static str = "derive it, or implement it in the crate that defines the trait";

    fn homed(&self, name: String) -> Homed {
        Homed { package: self.source.package().name().to_owned(), name }
    }
}

impl Hooks for MarkerHomes<'_> {
    fn item_trait(&mut self, item: &ItemTrait) -> Descent {
        let tagged = item.items.iter().find(|member| matches!(member, TraitItem::Type(_)));
        let acting = item.items.iter().find(|member| matches!(member, TraitItem::Fn(_) | TraitItem::Const(_)));
        let marker = tagged.filter(|_tag| acting.is_none()).map(|_tag| self.homed(item.ident.to_string()));
        self.facts.extend(marker.map(HomeFact::Marker));
        Descent::Into
    }

    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        let implemented = item.trait_.as_ref().and_then(|(_, path, _)| path.segments.last());
        let fact = implemented.map(|last| HomeFact::Implemented {
            at: self.homed(last.ident.to_string()),
            path: Arc::clone(self.source.shown()),
            line: item.span().start().line,
        });
        self.facts.extend(fact);
        Descent::Into
    }
}

impl<'file> Lint<'file> for MarkerHomes<'file> {
    const HEADLINE: &'static str = "a trait that only tags a type with associated types is implemented by its derive or in the crate that defines it";
    const READS: Reads = Reads::Every;

    type Fact = HomeFacts;

    fn new(source: &'file Source) -> MarkerHomes<'file> {
        MarkerHomes { source, facts: Vec::new() }
    }

    fn fact(self, _: &'file Source) -> HomeFacts {
        HomeFacts(self.facts)
    }
}

impl Fact for HomeFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let markers: BTreeSet<Homed> = self
            .0
            .iter()
            .filter_map(|fact| match fact {
                HomeFact::Marker(homed) => Some(homed.clone()),
                HomeFact::Implemented { .. } => None,
            })
            .collect();
        let named: BTreeSet<&str> = markers.iter().map(|homed| homed.name.as_str()).collect();
        self.0
            .iter()
            .filter_map(|fact| match fact {
                HomeFact::Implemented { at, path, line } => {
                    let away = named.contains(at.name.as_str()) && !markers.contains(at);
                    away.then(|| {
                        Found::at(*line, format_args!("impl {} by hand", at.name), MarkerHomes::FIX)
                            .in_file(<MarkerHomes<'_> as Lint<'_>>::HEADLINE, path)
                    })
                }
                HomeFact::Marker(_) => None,
            })
            .collect()
    }
}
