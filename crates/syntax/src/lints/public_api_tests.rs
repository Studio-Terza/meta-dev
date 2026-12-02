use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::finding::{Finding, Found};
use crate::gate::Gate;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::model::{Attributes, Function, Held, Impl, Invoked, Macro, MacroItem, Module};
use crate::source::{Place, Source};
use crate::tree::Tree;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum ApiFact {
    Found(Finding),
    Emitter(String),
    Invoked { name: String, path: Arc<Path>, line: usize },
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct ApiFacts(Vec<ApiFact>);
}

#[derive(Debug)]
pub(crate) struct PublicApiTests<'file> {
    source: &'file Source,
    facts: Vec<ApiFact>,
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
        self.facts.push(fact);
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
        let directory = self.source.real().parent().map_or_default(Path::to_path_buf);
        let source = Tree::lexical(&self.source.package().directory().join(PublicApiTests::SOURCE_DIRECTORY));
        let within = self.inline.iter().fold(PathBuf::new(), |inside, name| inside.join(name));
        let reaching = module
            .attributes()
            .text(PublicApiTests::PATH_ATTRIBUTE)
            .filter(|path| Tree::lexical(&directory.join(&within).join(&path.value)).starts_with(&source));
        self.facts.extend(reaching.map(|_| {
            let found = Found::at(
                module.name().line(),
                "test file includes a module from src with #[path]",
                "call the public API instead",
            );
            ApiFact::Found(found.in_file(PublicApiTests::HEADLINE, self.source.shown()))
        }));
    }

    fn emitter(definition: MacroItem<'_>) -> Option<ApiFact> {
        let name = definition.name()?;
        let invocation = definition.invocation();
        Some(invocation.invoked()).filter(|invoked| *invoked == Invoked::Defining)?;
        invocation.tokens().test_mark().map(|_mark| ApiFact::Emitter(name.text()))
    }
}

#[derive::hooked]
impl Hooks for PublicApiTests<'_> {
    fn module(&mut self, module: Module<'_>) -> Descent {
        let walked = self.entered(module.attributes(), module.name().line());
        walked.map_or_default(|_walked| {
            let unshipped = Some(self.source.place()).filter(|place| *place != Place::Shipped);
            unshipped.map_or_default(|_unshipped| self.reached(module));
            self.inline.push(module.name().text());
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
        self.facts.extend(PublicApiTests::emitter(definition));
        Descent::Into
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let calling = Some(invocation).filter(|call| call.invoked() == Invoked::Calling);
        let called = self.seen().and(self.shipped()).and(calling);
        let line = invocation.line();
        let marked = called.and_then(|call| call.tokens().test_mark());
        let invoked = called.and(invocation.path().single()).map(|name| ApiFact::Invoked {
            name: name.text(),
            path: Arc::clone(self.source.shown()),
            line,
        });
        let fact = marked.map_or(invoked, |_mark| Some(self.found_in_source(line)));
        self.facts.extend(fact);
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for PublicApiTests<'file> {
    const HEADLINE: &'static str = "tests go through public APIs";
    const READS: Reads = Reads::Every;

    type Fact = ApiFacts;

    fn new(source: &'file Source) -> PublicApiTests<'file> {
        PublicApiTests { source, facts: Vec::new(), inline: Vec::new(), hidden: 0 }
    }

    fn fact(self, _: &'file Source) -> ApiFacts {
        ApiFacts(self.facts)
    }
}

impl Fact for ApiFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let emitters: BTreeSet<String> = self
            .0
            .iter()
            .filter_map(|fact| match fact {
                ApiFact::Emitter(name) => Some(name.clone()),
                ApiFact::Found(_) | ApiFact::Invoked { .. } => None,
            })
            .collect();
        self.0
            .into_iter()
            .filter_map(|fact| match fact {
                ApiFact::Found(finding) => Some(finding),
                ApiFact::Invoked { name, path, line } => emitters.contains(&name).then(|| {
                    Found::at(line, PublicApiTests::IN_SOURCE, PublicApiTests::IN_SOURCE_FIX)
                        .in_file(PublicApiTests::HEADLINE, &path)
                }),
                ApiFact::Emitter(_) => None,
            })
            .collect()
    }
}
