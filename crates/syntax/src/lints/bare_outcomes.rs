use std::iter;

use pipeline::Gathered;

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks, Node, Nodes};
use crate::lint::{Lint, Telling};
use crate::model::{Function, Held, Impl, Segment, Signature, Type, TypePath};
use crate::source::Source;

#[derive(Debug, Default)]
pub(crate) struct BareOutcomes {
    found: Gathered<Found>,
    signed: Option<Signed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Signed {
    Ours,
    Theirs,
}

#[derive(Debug)]
enum Shape {
    Flag,
    Unit,
    Valued,
}

#[derive(Debug)]
struct Read<'signature> {
    unit: Option<Type<'signature>>,
    nested: Option<Segment<'signature>>,
}

impl Shape {
    const FLAG: &'static str = "bool";
    const RESULT: &'static str = "Result";
    const OPTION: &'static str = "Option";

    fn of(output: Option<Type<'_>>) -> Shape {
        output.and_then(Type::last).map_or(Shape::Valued, Shape::shaped)
    }

    fn shaped(outer: Segment<'_>) -> Shape {
        let peeled = iter::successors(Some(outer), |segment| Shape::read(*segment).nested);
        let last = peeled.last().unwrap_or(outer);
        match (last.name(), Shape::read(last).unit) {
            (ident, _) if ident == Shape::FLAG => Shape::Flag,
            (ident, Some(_)) if ident == Shape::RESULT => Shape::Unit,
            _ => Shape::Valued,
        }
    }

    fn read(last: Segment<'_>) -> Read<'_> {
        let first = last.types().next();
        let unit = first.filter(|argument| argument.tuple().is_some_and(|tuple| tuple.width() == 0));
        let wrapping = Some(last.name()).filter(|ident| *ident == Shape::RESULT || *ident == Shape::OPTION);
        let nested = wrapping
            .and(first)
            .and_then(Type::last)
            .filter(|inner| [Shape::FLAG, Shape::RESULT, Shape::OPTION].iter().any(|outcome| inner.name() == outcome));
        Read { unit, nested }
    }
}

impl BareOutcomes {
    pub(crate) const HEADLINE: &'static str =
        "a function returns what it found or made, never a bare outcome: no bool, no Result<(), E>, no Option<()>";
    pub(crate) const WITNESS: &'static str =
        "carry the thing that was found: the matched node, the value that passed, or an enum naming the case";
    const FIX: &'static str = "return what the check established or a receipt of what the effect did: an enum to match on, a Result carrying the value, or a proof type";

    fn shaped(signature: Signature<'_>) -> Option<Found> {
        let name = signature.name();
        match Shape::of(signature.output()) {
            Shape::Flag => Some(Found::at(name.line(), format_args!("fn {} -> bool", name.text()), BareOutcomes::FIX)),
            Shape::Unit => {
                Some(Found::at(name.line(), format_args!("fn {} -> Result<(), _>", name.text()), BareOutcomes::FIX))
            }
            Shape::Valued => None,
        }
    }
}

impl Hooks for BareOutcomes {
    const READS: Nodes = Nodes::of(&[Node::Impl, Node::Function, Node::TypePath]);

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        self.signed = Some(item.implemented().map_or(Signed::Ours, |_| Signed::Theirs));
        Descent::Into
    }

    fn function(&mut self, function: Function<'_>) -> Descent {
        let enclosing = self.signed.filter(|_| function.held() == Held::Member);
        let ours = (enclosing.unwrap_or(Signed::Ours) == Signed::Ours).then_some(function.signature());
        self.found.gathering(Vec::from_iter(ours.and_then(BareOutcomes::shaped)));
        Descent::Into
    }

    fn type_path(&mut self, written: TypePath<'_>) -> Descent {
        let last = written.path().last();
        let unit = last.and_then(|segment| Shape::read(segment).unit);
        let option = last.filter(|segment| segment.name() == Shape::OPTION && unit.is_some());
        let presence = option
            .map(|segment| Found::at(segment.name().line(), "Option<()>, a bool in disguise", BareOutcomes::WITNESS));
        self.found.gathering(Vec::from_iter(presence));
        Descent::Into
    }
}

impl<'file> Lint<'file> for BareOutcomes {
    const HEADLINE: &'static str = BareOutcomes::HEADLINE;

    fn new(_: &'file Source) -> BareOutcomes {
        BareOutcomes::default()
    }
}

impl<'file> Telling<'file> for BareOutcomes {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        Findings::found(BareOutcomes::HEADLINE, source.shown(), self.found)
    }
}
