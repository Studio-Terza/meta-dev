use std::collections::BTreeSet;
use std::sync::Arc;

use file_ports::Location;
use invariants::Ignoring;
use pipeline::{Gathered, Measure, Stepping, Walk};

use crate::claims::{Claim, Claims, Item, Kind, Mark, Place, Relation};
use crate::finding::{Finding, Findings, Found, Line};
use crate::gate::Gate;
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::ignored::Ignored;
use crate::known::Known;
use crate::lint::{Graph, Lint, Telling};
use crate::model::{Attributes, Function, Held, Impl, Invoked, Macro, MacroItem, Module};
use crate::named::Named;
use crate::resolved::Resolved;
use crate::source::Source;
use crate::workspace::Package;

#[derive(Debug)]
struct Within(Location);

impl Stepping for Within {
    type Item = Named;

    fn stepped(self, name: Named) -> Within {
        Within(self.0.join(name.read()))
    }
}

#[derive(Debug)]
pub(crate) struct PublicApiTests<'file> {
    source: &'file Source,
    found: Gathered<Found>,
    claims: Gathered<Claim>,
    inline: Vec<Named>,
    hidden: usize,
}

impl<'file> PublicApiTests<'file> {
    const IN_SOURCE: &'static str = "test code in src";
    const IN_SOURCE_FIX: &'static str = "move it to the package's tests directory and call the public API from there";
    const SOURCE_DIRECTORY: &'static str = "src";

    fn in_source(&mut self, line: Line) {
        let found = line.found(PublicApiTests::IN_SOURCE, PublicApiTests::IN_SOURCE_FIX);
        self.found.gathering(vec![found]);
    }

    fn shipped(&self) -> Option<Place> {
        Some(self.source.place()).filter(|place| *place == Place::Shipped)
    }

    fn seen(&self) -> Option<&'file Source> {
        (self.hidden == 0).then_some(self.source)
    }

    fn entered(&mut self, attributes: Attributes<'_>, line: Line) -> Option<Gate> {
        let walked = self.seen().and_then(|source| match (source.place(), attributes.gate()) {
            (Place::Shipped, Gate::Skipped) => {
                self.in_source(line);
                None
            }
            (Place::Shipped | Place::Tests | Place::Elsewhere, gate) => Some(gate),
        });
        self.hidden += usize::from(walked.is_none());
        walked
    }

    fn left(&mut self) -> Option<&'file Source> {
        let shown = self.seen();
        self.hidden = self.hidden.saturating_sub(1);
        shown
    }

    fn reached(&self, module: Module<'_>) -> Option<Found> {
        let own = self.source.inside()?;
        let directory = own.parent().unwrap_or_default();
        let source = Location::from(PublicApiTests::SOURCE_DIRECTORY);
        let within = Walk::stepped(Within(Location::default()), self.inline.iter().cloned()).0;
        let written = module.attributes().text(Known::Path)?;
        directory.join(&within).join(&written.value).normalized().strip_prefix(&source).ignoring(Ignored::Outside)?;
        let said = "test file includes a module from src with #[path]";
        Some(module.name().line().found(said, "call the public API instead"))
    }

    fn emitter(&self, definition: MacroItem<'_>) -> Option<Claim> {
        let name = definition.name()?;
        let invocation = definition.invocation();
        Some(invocation.invoked()).filter(|invoked| *invoked == Invoked::Defining)?;
        invocation.tokens().test_mark()?;
        let marked = self.source.item(Kind::Crate, &[]).marking(Mark::Tested);
        let named = self.source.item(Kind::Macro, &[name.text()]);
        Some(Claim::new(named, Relation::Holds, marked, Line::default()))
    }
}

impl Hooks for PublicApiTests<'_> {
    const READS: Nodes = Nodes::of(&[Node::Module, Node::Impl, Node::Function, Node::MacroItem, Node::Macro]);

    fn module(&mut self, module: Module<'_>) -> Descent {
        let walked = self.entered(module.attributes(), module.name().line());
        walked.map_or_default(|_walked| {
            let unshipped = Some(self.source.place()).filter(|place| *place != Place::Shipped);
            let reached = unshipped.and_then(|_unshipped| self.reached(module));
            self.found.gathering(Vec::from_iter(reached));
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
        self.claims.gathering(Vec::from_iter(self.emitter(definition)));
        Descent::Into
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let calling = Some(invocation).filter(|call| call.invoked() == Invoked::Calling);
        let called = self.seen().and(self.shipped()).and(calling);
        let line = invocation.line();
        let marked = called.and_then(|call| call.tokens().test_mark());
        let plain = called.filter(|_call| marked.is_none()).and(invocation.path().single());
        let invoked = plain.map(|name| {
            let named = self.source.item(Kind::Macro, &[name.text()]);
            self.source.states(Relation::Calls, named, line)
        });
        self.claims.gathering(Vec::from_iter(invoked));
        marked.map_or_default(|_mark| self.in_source(line));
        Expanded::Nothing
    }
}

impl<'file> Lint<'file> for PublicApiTests<'file> {
    const HEADLINE: &'static str = "tests go through public APIs";

    fn new(source: &'file Source) -> PublicApiTests<'file> {
        let (found, claims) = (Gathered::default(), Gathered::default());
        PublicApiTests { source, found, claims, inline: Vec::new(), hidden: 0 }
    }
}

impl<'file> Telling<'file> for PublicApiTests<'file> {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        source.flagged(PublicApiTests::HEADLINE, self.found)
    }
}

impl<'file> Graph<'file> for PublicApiTests<'file> {
    fn judged(resolved: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        let marked =
            resolved.stated(Relation::Holds).filter(|row| resolved.item(row.object).mark() == Some(Mark::Tested));
        let emitting = marked.map(|row| resolved.item(row.subject)).filter(|item| item.kind() == Kind::Macro);
        let emitters: BTreeSet<&str> = emitting.map(Item::shown).collect();
        let calling = resolved.stated(Relation::Calls);
        let calls = calling.filter(|row| {
            let called = resolved.item(row.object);
            called.kind() == Kind::Macro && emitters.contains(called.shown())
        });
        let called = calls.map(|row| {
            let found = row.line.found(PublicApiTests::IN_SOURCE, PublicApiTests::IN_SOURCE_FIX);
            found.in_file(PublicApiTests::HEADLINE, &resolved.filing(row.file).path)
        });
        called.collect()
    }

    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of(self.claims.iter().cloned())
    }
}
