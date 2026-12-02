use std::collections::BTreeSet;
use std::fmt;
use std::iter;
use std::path::Path;
use std::sync::Arc;

use proc_macro2::Ident;
use syn::{
    Expr, ExprLit, GenericArgument, ImplItemFn, ItemEnum, ItemFn, ItemImpl, ItemStruct, Lit, PathArguments,
    PathSegment, ReturnType, Signature, TraitItemFn, Type, TypePath,
};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Hooks};
use crate::lint::{Fact, Lint, Reads};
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
    Optional { failure: Named, function: String, path: Arc<Path>, line: usize },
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
    facts: Vec<OutcomeFact>,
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
    Optional(&'signature Ident),
    Valued,
}

#[derive(Debug)]
struct Read<'signature> {
    unit: Option<&'signature Type>,
    named: Option<&'signature Ident>,
    nested: Option<&'signature PathSegment>,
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

    fn of(output: &'signature ReturnType) -> Shape<'signature> {
        let returned = match output {
            ReturnType::Type(_, returned) => Shape::last(returned),
            ReturnType::Default => None,
        };
        returned.map_or(Shape::Valued, Shape::shaped)
    }

    fn shaped(outer: &'signature PathSegment) -> Shape<'signature> {
        let peeled = iter::successors(Some(outer), |segment| Shape::read(segment).nested);
        let last = peeled.last().unwrap_or(outer);
        let Read { unit, named, nested } = Shape::read(last);
        match (&last.ident, unit, named, nested) {
            (ident, _, _, _) if ident == Shape::FLAG => Shape::Flag,
            (ident, Some(_), _, _) if ident == Shape::RESULT => Shape::Unit,
            (ident, None, Some(failure), None) if ident == Shape::OPTION => Shape::Optional(failure),
            _ => Shape::Valued,
        }
    }

    fn read(last: &'signature PathSegment) -> Read<'signature> {
        let first = Shape::arguments(&last.arguments).next();
        let unit = first.filter(|argument| matches!(argument, Type::Tuple(tuple) if tuple.elems.is_empty()));
        let named = first.and_then(Shape::last).map(|segment| &segment.ident);
        let wrapping = Some(&last.ident).filter(|ident| *ident == Shape::RESULT || *ident == Shape::OPTION);
        let settled = last.ident == Shape::FLAG || (last.ident == Shape::RESULT && unit.is_some());
        let nested = wrapping
            .and(first)
            .and_then(Shape::last)
            .filter(|inner| [Shape::FLAG, Shape::RESULT, Shape::OPTION].iter().any(|outcome| inner.ident == outcome))
            .filter(|_inner| !settled);
        Read { unit, named, nested }
    }

    fn last(written: &Type) -> Option<&PathSegment> {
        match written {
            Type::Path(TypePath { qself: None, path }) => path.segments.last(),
            _ => None,
        }
    }

    fn arguments(arguments: &PathArguments) -> impl Iterator<Item = &Type> {
        let angled = match arguments {
            PathArguments::AngleBracketed(angled) => Some(angled.args.iter()),
            PathArguments::None | PathArguments::Parenthesized(_) => None,
        };
        angled.into_iter().flatten().filter_map(|argument| match argument {
            GenericArgument::Type(written) => Some(written),
            _ => None,
        })
    }

    fn exit<'path>(path: &'path syn::Path, last: &str) -> Option<&'path Ident> {
        let segments: Vec<&'path PathSegment> = path.segments.iter().collect();
        match segments.as_slice() {
            [.., owner, tail] if owner.ident == Shape::EXIT && tail.ident == last => Some(&tail.ident),
            _ => None,
        }
    }
}

impl BareOutcomes<'_> {
    const WITNESS: &'static str =
        "carry the thing that was found: the matched node, the value that passed, or an enum naming the case";
    const FORGED: &'static str = "a test's exit code comes only from a check: Passed::equal, when, succeeded or all";
    const FIX: &'static str = "return what the check established or a receipt of what the effect did: an enum to match on, a Result carrying the value, or a proof type";

    fn signed(&mut self, signature: &Signature, signed: Signed) -> Descent {
        let found = Some(signed).filter(|whose| *whose == Signed::Ours).and_then(|_| self.shaped(signature));
        self.facts.extend(found);
        Descent::Into
    }

    fn shaped(&self, signature: &Signature) -> Option<OutcomeFact> {
        let name = &signature.ident;
        match Shape::of(&signature.output) {
            Shape::Flag => Some(self.bare(name, format_args!("fn {name} -> bool"))),
            Shape::Unit => Some(self.bare(name, format_args!("fn {name} -> Result<(), _>"))),
            Shape::Optional(failure) => Some(OutcomeFact::Optional {
                failure: self.named(failure),
                function: name.to_string(),
                path: Arc::clone(self.source.shown()),
                line: name.span().start().line,
            }),
            Shape::Valued => None,
        }
    }

    fn bare(&self, name: &Ident, problem: impl fmt::Display) -> OutcomeFact {
        OutcomeFact::Bare(
            Found::spanned(name.span(), problem, BareOutcomes::FIX)
                .in_file(BareOutcomes::HEADLINE, self.source.shown()),
        )
    }

    fn enclosing(&self) -> Signed {
        self.impls.last().copied().unwrap_or(Signed::Ours)
    }

    fn named(&self, ident: &Ident) -> Named {
        Named { crate_name: self.source.package().crate_name(), name: ident.to_string() }
    }

    fn declared(&mut self, ident: &Ident) -> Descent {
        self.facts.push(OutcomeFact::Declared(self.named(ident)));
        Descent::Into
    }
}

impl Hooks for BareOutcomes<'_> {
    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        let implemented = item.trait_.as_ref().and_then(|(_, named, _)| named.segments.last());
        let failure = implemented
            .filter(|last| last.ident == Shape::ERROR)
            .and_then(|_| Shape::last(&item.self_ty))
            .map(|failure| OutcomeFact::Failure(self.named(&failure.ident)));
        self.facts.extend(failure);
        self.impls.push(implemented.map_or(Signed::Ours, |_| Signed::Theirs));
        Descent::Into
    }

    fn left_item_impl(&mut self, _: &ItemImpl) {
        self.impls.pop();
    }

    fn item_fn(&mut self, function: &ItemFn) -> Descent {
        self.signed(&function.sig, Signed::Ours)
    }

    fn impl_item_fn(&mut self, function: &ImplItemFn) -> Descent {
        self.signed(&function.sig, self.enclosing())
    }

    fn trait_item_fn(&mut self, function: &TraitItemFn) -> Descent {
        self.signed(&function.sig, Signed::Ours)
    }

    fn type_path(&mut self, written: &TypePath) -> Descent {
        let last = written.path.segments.last();
        let arguments = || last.into_iter().flat_map(|segment| Shape::arguments(&segment.arguments));
        let failure = last
            .filter(|segment| segment.ident == Shape::RESULT)
            .and(arguments().nth(1))
            .and_then(Shape::last)
            .map(|failure| OutcomeFact::Failure(self.named(&failure.ident)));
        let unit = arguments().next().filter(|only| matches!(only, Type::Tuple(tuple) if tuple.elems.is_empty()));
        let option = last.filter(|segment| segment.ident == Shape::OPTION).and(unit).and(last);
        let presence = option.map(|segment| {
            OutcomeFact::Bare(
                Found::spanned(segment.ident.span(), "Option<()>, a bool in disguise", BareOutcomes::WITNESS)
                    .in_file(BareOutcomes::HEADLINE, self.source.shown()),
            )
        });
        self.facts.extend(failure.into_iter().chain(presence));
        Descent::Into
    }

    fn item_struct(&mut self, item: &ItemStruct) -> Descent {
        self.declared(&item.ident)
    }

    fn expr(&mut self, written: &Expr) -> Descent {
        let tested = Some(self.source.place()).filter(|place| *place == Place::Tests);
        let forging = match written {
            Expr::Path(constant) => Shape::exit(&constant.path, Shape::SUCCESS),
            Expr::Call(call) => {
                let zero = call.args.first().filter(|argument| {
                    matches!(argument, Expr::Lit(ExprLit { lit: Lit::Int(integer), .. }) if integer.base10_digits() == Shape::ZERO)
                });
                match &*call.func {
                    Expr::Path(called) => zero.and_then(|_| Shape::exit(&called.path, Shape::FROM)),
                    _ => None,
                }
            }
            _ => None,
        };
        let (maker, arguments) = match written {
            Expr::Call(call) => match &*call.func {
                Expr::Path(called) => (called.path.get_ident().filter(|name| *name == Shape::SOME), Some(&call.args)),
                _ => (None, None),
            },
            Expr::MethodCall(call) => (Some(&call.method).filter(|name| *name == Shape::THEN_SOME), Some(&call.args)),
            _ => (None, None),
        };
        let units: Vec<&Expr> = arguments.into_iter().flatten().collect();
        let making = match units.as_slice() {
            [Expr::Tuple(tuple)] if tuple.elems.is_empty() => maker,
            _ => None,
        };
        let forged = tested.and(forging).map(|ident| {
            OutcomeFact::Bare(
                Found::spanned(ident.span(), format_args!("ExitCode::{ident} written in a test"), BareOutcomes::FORGED)
                    .in_file(BareOutcomes::HEADLINE, self.source.shown()),
            )
        });
        let made = making.map(|ident| {
            OutcomeFact::Bare(
                Found::spanned(ident.span(), format_args!("{ident}(()) builds an Option<()>"), BareOutcomes::WITNESS)
                    .in_file(BareOutcomes::HEADLINE, self.source.shown()),
            )
        });
        self.facts.extend(forged.into_iter().chain(made));
        Descent::Into
    }

    fn item_enum(&mut self, item: &ItemEnum) -> Descent {
        self.declared(&item.ident)
    }
}

impl<'file> Lint<'file> for BareOutcomes<'file> {
    const HEADLINE: &'static str = "a function returns what it found or made, never a bare outcome: no bool, no Result<(), E>, no Option<()>, no Option of a failure";
    const READS: Reads = Reads::All;

    type Fact = OutcomeFacts;

    fn new(source: &'file Source) -> BareOutcomes<'file> {
        BareOutcomes { source, facts: Vec::new(), impls: Vec::new() }
    }

    fn fact(self, _: &'file Source) -> OutcomeFacts {
        OutcomeFacts(self.facts)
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
