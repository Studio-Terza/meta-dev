use std::collections::BTreeSet;
use std::slice;
use std::sync::Arc;

use file_ports::Location;
use pipeline::{Gathered, Measure, Stepping, Walk};

use newtype::Wrapping;

use crate::afforded::Afforded;
use crate::claims::{Claim, Claims, Item, Kind, Mark, Relation};
use crate::finding::{Finding, Findings, Found};
use crate::gate::Gate;
use crate::hooks::{Descent, Expanded, reads};
use crate::lint::{Graph, Lint, Telling};
use crate::model::{Attributes, Function, Held, Impl, Invoked, Macro, MacroItem, Module};
use crate::resolved::{Resolved, Row};
use crate::source::{Place, Source};
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum ApiFact {
    Found(Finding),
    Emitter(String),
    Invoked { name: String, line: usize },
}

#[derive(Debug)]
struct Within(Location);

#[derive(Debug)]
struct Inline(String);

impl Stepping for Within {
    type Item = Inline;

    fn stepped(self, name: Inline) -> Within {
        Within(self.0.join(name.0))
    }
}

#[derive(Debug)]
pub(crate) struct PublicApiTests<'file> {
    source: &'file Source,
    facts: Gathered<ApiFact>,
    inline: Vec<String>,
    hidden: usize,
}

impl<'file> PublicApiTests<'file> {
    const IN_SOURCE: &'static str = "test code in src";
    const IN_SOURCE_FIX: &'static str = "move it to the package's tests directory and call the public API from there";
    const SOURCE_DIRECTORY: &'static str = "src";
    const PATH_ATTRIBUTE: &'static str = "path";

    fn in_source(&mut self, line: usize) {
        let fact = self.found_in_source(line);
        self.facts.gathering(vec![fact]);
    }

    fn found_in_source(&self, line: usize) -> ApiFact {
        let found = Found::at(line, PublicApiTests::IN_SOURCE, PublicApiTests::IN_SOURCE_FIX);
        ApiFact::Found(found.in_file(PublicApiTests::HEADLINE, self.source.shown()))
    }

    fn shipped(&self) -> Option<Place> {
        Some(self.source.place()).filter(|place| *place == Place::Shipped)
    }

    fn seen(&self) -> Option<&'file Source> {
        (self.hidden == 0).then_some(self.source)
    }

    fn entered(&mut self, attributes: Attributes<'_>, line: usize) -> Option<Gate> {
        let walked = self.seen().and_then(|_seen| {
            let gate = attributes.gate();
            let skipped = self.shipped().and_then(|_shipped| gate.only(Gate::Skipped));
            skipped.map_or_default(|_skipped| self.in_source(line));
            match skipped {
                Some(_skipped) => None,
                None => Some(gate),
            }
        });
        self.hidden += usize::from(walked.is_none());
        walked
    }

    fn left(&mut self) -> Option<&'file Source> {
        let shown = self.seen();
        self.hidden = self.hidden.saturating_sub(1);
        shown
    }

    fn reached(&mut self, module: Module<'_>) {
        let directory = self.source.real().parent().unwrap_or_default();
        let source = self.source.package().directory().join(PublicApiTests::SOURCE_DIRECTORY).normalized();
        let within = Walk::stepped(Within(Location::default()), self.inline.iter().cloned().map(Inline)).0;
        let reaching = module
            .attributes()
            .text(PublicApiTests::PATH_ATTRIBUTE)
            .filter(|path| directory.join(&within).join(&path.value).normalized().under(&source).is_some());
        let fact = reaching.map(|_| {
            let found = Found::at(
                module.name().line(),
                "test file includes a module from src with #[path]",
                "call the public API instead",
            );
            ApiFact::Found(found.in_file(PublicApiTests::HEADLINE, self.source.shown()))
        });
        self.facts.gathering(Vec::from_iter(fact));
    }

    fn emitter(definition: MacroItem<'_>) -> Option<ApiFact> {
        let name = definition.name()?;
        let invocation = definition.invocation();
        Some(invocation.invoked()).filter(|invoked| *invoked == Invoked::Defining)?;
        invocation.tokens().test_mark().map(|_mark| ApiFact::Emitter(name.text()))
    }
}

reads! {
    impl Hooks for PublicApiTests<'_> {
        fn module(&mut self, module: Module<'_>) -> Descent {
            let walked = self.entered(module.attributes(), module.name().line());
            walked.map_or_default(|_walked| {
                let unshipped = Some(self.source.place()).filter(|place| *place != Place::Shipped);
                unshipped.map_or_default(|_unshipped| self.reached(module));
                self.inline.joining(vec![module.name().text()]);
            });
            Descent::Into
        }

        fn left_module(&mut self, _: Module<'_>) {
            self.left().map_or_default(|_shown| {
                self.inline.pop();
            });
        }

        fn implementation(&mut self, item: Impl<'_>) -> Descent {
            self.entered(item.attributes(), item.line());
            Descent::Into
        }

        fn left_implementation(&mut self, _: Impl<'_>) {
            self.left();
        }

        fn function(&mut self, function: Function<'_>) -> Descent {
            let line = function.signature().name().line();
            let attributes = function.attributes();
            let walked = match function.held() {
                Held::Declared => None,
                Held::Free | Held::Member => self.entered(attributes, line),
            };
            let free = Some(function.held()).filter(|held| *held == Held::Free);
            let marked = walked.and(free).and(self.shipped()).and(attributes.test_mark());
            marked.map_or_default(|_| self.in_source(line));
            Descent::Into
        }

        fn left_function(&mut self, function: Function<'_>) {
            match function.held() {
                Held::Declared => {}
                Held::Free | Held::Member => {
                    self.left();
                }
            }
        }

        fn macro_item(&mut self, definition: MacroItem<'_>) -> Descent {
            self.facts.gathering(Vec::from_iter(PublicApiTests::emitter(definition)));
            Descent::Into
        }

        fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
            let calling = Some(invocation).filter(|call| call.invoked() == Invoked::Calling);
            let called = self.seen().and(self.shipped()).and(calling);
            let line = invocation.line();
            let marked = called.and_then(|call| call.tokens().test_mark());
            let invoked =
                called.and(invocation.path().single()).map(|name| ApiFact::Invoked { name: name.text(), line });
            let fact = marked.map_or(invoked, |_mark| Some(self.found_in_source(line)));
            self.facts.gathering(Vec::from_iter(fact));
            Expanded::Nothing
        }
    }
}

impl<'file> Lint<'file> for PublicApiTests<'file> {
    const HEADLINE: &'static str = "tests go through public APIs";

    fn new(source: &'file Source) -> PublicApiTests<'file> {
        PublicApiTests { source, facts: Gathered::default(), inline: Vec::new(), hidden: 0 }
    }
}

impl<'file> Telling<'file> for PublicApiTests<'file> {
    type Fact = Findings;

    fn fact(self, _source: &'file Source) -> Findings {
        let found = self.facts.into_iter().filter_map(|fact| match fact {
            ApiFact::Found(finding) => Some(finding),
            ApiFact::Emitter(_) | ApiFact::Invoked { .. } => None,
        });
        Findings::held(found)
    }
}

impl<'file> Graph<'file> for PublicApiTests<'file> {
    fn judged(afforded: &Afforded<'_>, _: &[Arc<Package>]) -> Vec<Finding> {
        PublicApiTests::judging(afforded.resolved())
    }

    fn claimed(&self, source: &'file Source) -> Claims {
        let krate = source.package().crate_name();
        let file = Item::file(&krate, source.shown());
        let held = self.facts.iter().filter_map(|fact| match fact {
            ApiFact::Emitter(name) => {
                let marked = Item::marked(&krate, Mark::Tested);
                Some(Claim::new(Item::of(Kind::Macro, &krate, slice::from_ref(name)), Relation::Holds, marked, 0))
            }
            ApiFact::Invoked { name, line } => {
                let called = Item::of(Kind::Macro, &krate, slice::from_ref(name));
                Some(Claim::new(file.clone(), Relation::Calls, called, *line))
            }
            ApiFact::Found(_) => None,
        });
        Claims::of(held)
    }
}

impl PublicApiTests<'_> {
    fn judging(resolved: &Resolved) -> Vec<Finding> {
        let marking = |row: &Row| {
            let marked = resolved.item(row.object).holds(Mark::Tested);
            marked.and_then(|_marked| resolved.item(row.subject).kinded(Kind::Macro)).map(Item::shown)
        };
        let emitters: BTreeSet<&str> = resolved.stated(Relation::Holds).filter_map(marking).collect();
        let calling = resolved.stated(Relation::Calls);
        let calls = calling.filter(|row| {
            resolved.item(row.object).kinded(Kind::Macro).is_some_and(|called| emitters.contains(called.shown()))
        });
        let called = calls.map(|row| {
            let found = Found::at(*row.line.inner(), PublicApiTests::IN_SOURCE, PublicApiTests::IN_SOURCE_FIX);
            found.in_file(PublicApiTests::HEADLINE, &resolved.filing(row.file).path)
        });
        called.collect()
    }
}
