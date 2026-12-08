use std::collections::BTreeSet;
use std::fmt;
use std::iter;
use std::sync::Arc;

use file_ports::Location;
use pipeline::{Gathered, Measure};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Fact, Lint};
use crate::model::{
    Enum, Expr, ExprKind, Function, Held, Impl, LiteralKind, Name, Segment, Signature, Struct, Type, TypePath,
};
use crate::source::{Place, Source};
use crate::workspace::Package;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Named {
    crate_name: String,
    name: String,
}

#[derive(Debug)]
pub(crate) enum OutcomeFact {
    Bare(Finding),
    Optional { failure: Named, function: String, path: Arc<Location>, line: usize },
    Failure(Named),
    Declared(Named),
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct OutcomeFacts(Vec<OutcomeFact>);
}

#[derive(Debug)]
pub(crate) struct BareOutcomes<'file> {
    source: &'file Source,
    facts: Gathered<OutcomeFact>,
    impls: Vec<Signed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Signed {
    Ours,
    Theirs,
}

#[derive(Debug)]
enum Shape<'signature> {
    Flag,
    Unit,
    Optional(Name<'signature>),
    Valued,
}

#[derive(Debug)]
struct Read<'signature> {
    unit: Option<Type<'signature>>,
    named: Option<Name<'signature>>,
    nested: Option<Segment<'signature>>,
}

impl<'signature> Shape<'signature> {
    const FLAG: &'static str = "bool";
    const RESULT: &'static str = "Result";
    const OPTION: &'static str = "Option";
    const ERROR: &'static str = "Error";
    const EXIT: &'static str = "ExitCode";
    const SUCCESS: &'static str = "SUCCESS";
    const FROM: &'static str = "from";
    const ZERO: &'static str = "0";
    const SOME: &'static str = "Some";
    const THEN_SOME: &'static str = "then_some";

    fn of(output: Option<Type<'signature>>) -> Shape<'signature> {
        output.and_then(Type::last).map_or(Shape::Valued, Shape::shaped)
    }

    fn shaped(outer: Segment<'signature>) -> Shape<'signature> {
        let peeled = iter::successors(Some(outer), |segment| Shape::read(*segment).nested);
        let last = peeled.last().unwrap_or(outer);
        let Read { unit, named, nested } = Shape::read(last);
        match (last.name(), unit, named, nested) {
            (ident, _, _, _) if ident == Shape::FLAG => Shape::Flag,
            (ident, Some(_), _, _) if ident == Shape::RESULT => Shape::Unit,
            (ident, None, Some(failure), None) if ident == Shape::OPTION => Shape::Optional(failure),
            _ => Shape::Valued,
        }
    }

    fn read(last: Segment<'signature>) -> Read<'signature> {
        let first = last.types().next();
        let unit = first.filter(|argument| argument.tuple().is_some_and(|tuple| tuple.width() == 0));
        let named = first.and_then(Type::last).map(Segment::name);
        let wrapping = Some(last.name()).filter(|ident| *ident == Shape::RESULT || *ident == Shape::OPTION);
        let nested = wrapping
            .and(first)
            .and_then(Type::last)
            .filter(|inner| [Shape::FLAG, Shape::RESULT, Shape::OPTION].iter().any(|outcome| inner.name() == outcome));
        Read { unit, named, nested }
    }

    fn exit<'path>(path: crate::model::Path<'path>, last: &str) -> Option<Name<'path>> {
        let segments: Vec<Name<'_>> = path.names().collect();
        match segments.as_slice() {
            [.., owner, tail] if *owner == Shape::EXIT && *tail == last => Some(*tail),
            _ => None,
        }
    }
}

impl BareOutcomes<'_> {
    const WITNESS: &'static str =
        "carry the thing that was found: the matched node, the value that passed, or an enum naming the case";
    const FORGED: &'static str = "a test's exit code comes only from a check: Passed::equal, when, succeeded or all";
    const FIX: &'static str = "return what the check established or a receipt of what the effect did: an enum to match on, a Result carrying the value, or a proof type";

    fn shaped(&self, signature: Signature<'_>) -> Option<OutcomeFact> {
        let name = signature.name();
        match Shape::of(signature.output()) {
            Shape::Flag => Some(self.bare(name.line(), format_args!("fn {} -> bool", name.text()), BareOutcomes::FIX)),
            Shape::Unit => {
                Some(self.bare(name.line(), format_args!("fn {} -> Result<(), _>", name.text()), BareOutcomes::FIX))
            }
            Shape::Optional(failure) => Some(OutcomeFact::Optional {
                failure: self.named(failure),
                function: name.text(),
                path: Arc::clone(self.source.shown()),
                line: name.line(),
            }),
            Shape::Valued => None,
        }
    }

    fn bare(&self, line: usize, problem: impl fmt::Display, fix: &'static str) -> OutcomeFact {
        OutcomeFact::Bare(Found::at(line, problem, fix).in_file(BareOutcomes::HEADLINE, self.source.shown()))
    }

    fn named(&self, ident: Name<'_>) -> Named {
        Named { crate_name: self.source.package().crate_name(), name: ident.text() }
    }

    fn declared(&mut self, ident: Name<'_>) -> Descent {
        self.facts.gathering(vec![OutcomeFact::Declared(self.named(ident))]);
        Descent::Into
    }

    fn unit(written: Expr<'_>) -> Option<Expr<'_>> {
        Some(written).filter(|unit| matches!(unit.kind(), ExprKind::Tuple(tuple) if tuple.iter().len() == 0))
    }
}

impl Hooks for BareOutcomes<'_> {
    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let implemented = item.implemented().and_then(|path| path.names().next_back());
        let failure = implemented
            .filter(|last| *last == Shape::ERROR)
            .and_then(|_| item.ty().last())
            .map(|failure| OutcomeFact::Failure(self.named(failure.name())));
        self.facts.gathering(Vec::from_iter(failure));
        self.impls.joining(vec![implemented.map_or(Signed::Ours, |_| Signed::Theirs)]);
        Descent::Into
    }

    fn left_implementation(&mut self, _: Impl<'_>) {
        self.impls.pop();
    }

    fn function(&mut self, function: Function<'_>) -> Descent {
        let enclosing = self.impls.last().copied().filter(|_| function.held() == Held::Member);
        let ours = (enclosing.unwrap_or(Signed::Ours) == Signed::Ours).then_some(function.signature());
        self.facts.gathering(Vec::from_iter(ours.and_then(|signature| self.shaped(signature))));
        Descent::Into
    }

    fn type_path(&mut self, written: TypePath<'_>) -> Descent {
        let last = written.path().last();
        let arguments = || last.into_iter().flat_map(Segment::types);
        let failure = last
            .filter(|segment| segment.name() == Shape::RESULT)
            .and(arguments().nth(1))
            .and_then(Type::last)
            .map(|failure| OutcomeFact::Failure(self.named(failure.name())));
        let unit = arguments().next().and_then(Type::tuple).filter(|tuple| tuple.width() == 0);
        let option = last.filter(|segment| segment.name() == Shape::OPTION).and(unit).and(last);
        let presence = option
            .map(|segment| self.bare(segment.name().line(), "Option<()>, a bool in disguise", BareOutcomes::WITNESS));
        self.facts.gathering(failure.into_iter().chain(presence).collect());
        Descent::Into
    }

    fn structure(&mut self, item: Struct<'_>) -> Descent {
        self.declared(item.name())
    }

    fn expr(&mut self, written: Expr<'_>) -> Descent {
        let tested = Some(self.source.place()).filter(|place| *place == Place::Tests);
        let forging = match written.kind() {
            ExprKind::Path(constant) => Shape::exit(constant, Shape::SUCCESS),
            ExprKind::Call(call) => {
                let zero = call.args().next().filter(|argument| {
                    matches!(argument.kind(), ExprKind::Lit(literal) if matches!(literal.kind(), LiteralKind::Integer(digits) if digits == Shape::ZERO))
                });
                match call.func().kind() {
                    ExprKind::Path(called) => zero.and_then(|_| Shape::exit(called, Shape::FROM)),
                    _ => None,
                }
            }
            _ => None,
        };
        let (maker, arguments): (Option<Name<'_>>, Vec<Expr<'_>>) = match written.kind() {
            ExprKind::Call(call) => match call.func().kind() {
                ExprKind::Path(called) => (called.single().filter(|name| *name == Shape::SOME), call.args().collect()),
                _ => (None, Vec::new()),
            },
            ExprKind::MethodCall(call) => {
                (Some(call.method()).filter(|name| *name == Shape::THEN_SOME), call.args().collect())
            }
            _ => (None, Vec::new()),
        };
        let making = match arguments.as_slice() {
            [only] => BareOutcomes::unit(*only).and(maker),
            _ => None,
        };
        let forged = tested.and(forging).map(|ident| {
            self.bare(ident.line(), format_args!("ExitCode::{} written in a test", ident.text()), BareOutcomes::FORGED)
        });
        let made = making.map(|ident| {
            self.bare(ident.line(), format_args!("{}(()) builds an Option<()>", ident.text()), BareOutcomes::WITNESS)
        });
        self.facts.gathering(forged.into_iter().chain(made).collect());
        Descent::Into
    }

    fn enumeration(&mut self, item: Enum<'_>) -> Descent {
        self.declared(item.name())
    }
}

impl<'file> Lint<'file> for BareOutcomes<'file> {
    const HEADLINE: &'static str = "a function returns what it found or made, never a bare outcome: no bool, no Result<(), E>, no Option<()>, no Option of a failure";

    type Fact = OutcomeFacts;

    fn new(source: &'file Source) -> BareOutcomes<'file> {
        BareOutcomes { source, facts: Gathered::default(), impls: Vec::new() }
    }

    fn fact(self, _: &'file Source) -> OutcomeFacts {
        OutcomeFacts(self.facts.into_iter().collect())
    }
}

impl Fact for OutcomeFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let failures: BTreeSet<Named> = self
            .0
            .iter()
            .filter_map(|fact| match fact {
                OutcomeFact::Failure(named) => Some(named.clone()),
                OutcomeFact::Declared(_) | OutcomeFact::Bare(_) | OutcomeFact::Optional { .. } => None,
            })
            .collect();
        let declared: BTreeSet<Named> = self
            .0
            .iter()
            .filter_map(|fact| match fact {
                OutcomeFact::Declared(named) => Some(named.clone()),
                OutcomeFact::Failure(_) | OutcomeFact::Bare(_) | OutcomeFact::Optional { .. } => None,
            })
            .collect();
        let anywhere: BTreeSet<&str> = failures.iter().map(|named| named.name.as_str()).collect();
        self.0
            .into_iter()
            .filter_map(|fact| match fact {
                OutcomeFact::Bare(finding) => Some(finding),
                OutcomeFact::Optional { failure, function, path, line } => {
                    let own = Some(&failure).filter(|named| declared.contains(*named));
                    let failing =
                        own.map_or_else(|| anywhere.contains(failure.name.as_str()), |named| failures.contains(named));
                    failing.then(|| {
                        Found::at(line, format_args!("fn {function} -> Option<{}>", failure.name), BareOutcomes::FIX)
                            .in_file(BareOutcomes::HEADLINE, &path)
                    })
                }
                OutcomeFact::Failure(_) | OutcomeFact::Declared(_) => None,
            })
            .collect()
    }
}
