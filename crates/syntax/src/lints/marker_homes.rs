use std::collections::BTreeSet;
use std::sync::Arc;

use file_ports::Location;
use pipeline::Gathered;

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Fact, Lint};
use crate::model::{Attribute, Impl, Trait};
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
    Implemented { at: Homed, path: Arc<Location>, line: usize },
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct HomeFacts(Vec<HomeFact>);
}

#[derive(Debug)]
pub(crate) struct MarkerHomes<'file> {
    source: &'file Source,
    facts: Gathered<HomeFact>,
}

impl MarkerHomes<'_> {
    const FIX: &'static str = "derive it, or implement it in the crate that defines the trait";

    fn homed(&self, name: String) -> Homed {
        Homed { package: self.source.package().name().to_owned(), name }
    }
}

impl Hooks for MarkerHomes<'_> {
    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        let marker = (item.actions() == 0).then(|| item.name().text());
        let fact = marker.map(|name| HomeFact::Marker(self.homed(name)));
        self.facts.gathering(Vec::from_iter(fact));
        Descent::Into
    }

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let implemented = item.implemented().and_then(|path| path.names().next_back());
        let opening = item.attributes().iter().next().map_or(item.line(), Attribute::line);
        let fact = implemented.map(|last| HomeFact::Implemented {
            at: self.homed(last.text()),
            path: Arc::clone(self.source.shown()),
            line: opening,
        });
        self.facts.gathering(Vec::from_iter(fact));
        Descent::Into
    }
}

impl<'file> Lint<'file> for MarkerHomes<'file> {
    const HEADLINE: &'static str =
        "a trait with no fns and no consts is implemented by its derive or in the crate that defines it";

    type Fact = HomeFacts;

    fn new(source: &'file Source) -> MarkerHomes<'file> {
        MarkerHomes { source, facts: Gathered::default() }
    }

    fn fact(self, _: &'file Source) -> HomeFacts {
        HomeFacts(self.facts.into_iter().collect())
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
