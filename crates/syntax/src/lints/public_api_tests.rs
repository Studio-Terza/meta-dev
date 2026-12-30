use file_ports::{Line, Location};
use pipeline::Measure;

use crate::finding::{Findings, Found};
use crate::gate::Gate;
use crate::headline::Headline;
use crate::hooks::{Descent, Expanded, Hooks, Node};
use crate::lint::{Lint, Telling};
use crate::model::{Attributes, Function, Held, Impl, Invoked, Macro, Module};
use crate::source::{Place, Source};

#[derive(Debug)]
pub(crate) struct PublicApiTests<'file> {
    source: &'file Source,
    found: Vec<Found>,
    inline: Vec<Location>,
    hidden: usize,
}

impl PublicApiTests<'_> {
    const IN_SOURCE: &'static str = "test code in src";
    const IN_SOURCE_FIX: &'static str = "move it to the package's tests directory and call the public API from there";
    const PATH_ATTRIBUTE: &'static str = "path";

    fn in_source(&mut self, line: Line) {
        self.found.joining(vec![Found::at(line, PublicApiTests::IN_SOURCE, PublicApiTests::IN_SOURCE_FIX)]);
    }

    fn shipped(&self) -> Option<Place> {
        Some(self.source.place()).filter(|place| *place == Place::Shipped)
    }

    fn seen(&self) -> Option<Place> {
        (self.hidden == 0).then(|| self.source.place())
    }

    fn entered(&mut self, attributes: Attributes<'_>, line: Line) -> Option<Gate> {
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

    fn left(&mut self) -> Option<Place> {
        let shown = self.seen();
        self.hidden = self.hidden.saturating_sub(1);
        shown
    }

    fn reached(&mut self, module: Module<'_>, within: &Location) {
        let reaching = module
            .attributes()
            .text(PublicApiTests::PATH_ATTRIBUTE)
            .filter(|path| self.source.landing(&within.join(path.to_string())) == Place::Shipped);
        let found = reaching.map(|_| {
            Found::at(
                module.name().line(),
                "test file includes a module from src with #[path]",
                "call the public API instead",
            )
        });
        self.found.joining(Vec::from_iter(found));
    }
}

impl Hooks for PublicApiTests<'_> {
    const READS: &'static [Node] = &[Node::Module, Node::Impl, Node::Function];

    fn module(&mut self, module: Module<'_>) -> Descent {
        let walked = self.entered(module.attributes(), module.name().line());
        walked.map_or_default(|_walked| {
            let unshipped = Some(self.source.place()).filter(|place| *place != Place::Shipped);
            let within = self.inline.last().cloned().unwrap_or_default();
            unshipped.map_or_default(|_unshipped| self.reached(module, &within));
            self.inline.joining(vec![within.join(module.name())]);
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

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let calling = Some(invocation).filter(|call| call.invoked() == Invoked::Calling);
        let called = self.seen().and(self.shipped()).and(calling);
        let marked = called.and_then(|call| call.tokens().test_mark());
        marked.map_or_default(|_mark| self.in_source(invocation.line()));
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for PublicApiTests<'file> {
    const HEADLINE: Headline = Headline::PublicApiTests;

    fn new(source: &'file Source) -> PublicApiTests<'file> {
        PublicApiTests { source, found: Vec::new(), inline: Vec::new(), hidden: 0 }
    }
}

impl<'file> Telling<'file> for PublicApiTests<'file> {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        source.findings(PublicApiTests::HEADLINE, self.found)
    }
}
