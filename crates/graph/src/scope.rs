use std::collections::BTreeSet;
use std::{fmt, slice};

use rustdoc_types::{
    AssocItemConstraintKind, Crate, Function, GenericArg, GenericArgs, GenericBound, GenericParamDefKind, Generics, Id,
    Item, ItemEnum, Path, Struct, StructKind, Term, Type, Variant, VariantKind, WherePredicate,
};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Signature<'doc> {
    name: &'doc str,
    owners: BTreeSet<&'doc [String]>,
    from: BTreeSet<&'doc [String]>,
    output: BTreeSet<&'doc [String]>,
    taken: BTreeSet<&'doc [String]>,
    given: BTreeSet<&'doc [String]>,
    at: String,
}

impl fmt::Display for Signature<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name)
    }
}

impl<'doc> Signature<'doc> {
    pub(crate) fn unborne(&self) -> Option<&Signature<'doc>> {
        self.owners.is_empty().then_some(self)
    }

    pub(crate) fn joins(&self) -> impl Iterator<Item = [&'doc [String]; 2]> {
        let pairs = self.from.iter().flat_map(|from| self.output.iter().map(move |output| [*from, *output]));
        pairs.filter(|[from, output]| from != output)
    }

    pub(crate) fn gives(&self, holds: &BTreeSet<[&'doc [String]; 2]>) -> impl Iterator<Item = String> {
        let pairs = self.taken.iter().flat_map(|input| self.given.iter().map(move |part| [*input, *part]));
        pairs.filter(|pair| holds.contains(pair)).map(|[input, part]| {
            format!("{}: {} gives out {}, which {} holds\n", self.at, self.name, part.join("::"), input.join("::"))
        })
    }
}

#[derive(Clone, Copy, Debug)]
enum Reading {
    Reached,
    Whole,
}

#[derive(Clone, Debug)]
pub(crate) struct Scope<'doc> {
    docs: &'doc [Crate],
    reading: Reading,
    doc: &'doc Crate,
    items: &'doc [Id],
    generics: Vec<&'doc Generics>,
    me: BTreeSet<&'doc [String]>,
}

impl<'doc> Scope<'doc> {
    const DEEP: usize = 40;
    const BOUND: usize = 8;
    const OWN: &'static str = "Self";
    const RECEIVER: &'static str = "self";

    pub(crate) fn of(docs: &'doc [Crate], doc: &'doc Crate) -> Scope<'doc> {
        Scope { docs, reading: Reading::Reached, doc, items: &[], generics: Vec::new(), me: BTreeSet::new() }
    }

    pub(crate) fn within(
        &self,
        items: &'doc [Id],
        generics: &'doc Generics,
        me: BTreeSet<&'doc [String]>,
    ) -> Scope<'doc> {
        Scope { items, generics: vec![generics], me, ..self.clone() }
    }

    pub(crate) fn path(&self, id: Id) -> Option<&'doc [String]> {
        self.doc.paths.get(&id).map(|named| named.path.as_slice())
    }

    pub(crate) fn bearer(&self, said: &Type) -> Option<&'doc [String]> {
        match said {
            Type::ResolvedPath(path) => self.path(path.id),
            Type::BorrowedRef { type_: inner, .. } => self.bearer(inner),
            _ => None,
        }
    }

    fn own(&self) -> impl Iterator<Item = &'doc Item> {
        self.items.iter().filter_map(|id| self.doc.index.get(id))
    }

    pub(crate) fn names(&self, said: &'doc Type, depth: usize) -> BTreeSet<&'doc [String]> {
        let deeper = depth + 1;
        match said {
            _ if depth > Scope::DEEP => BTreeSet::new(),
            Type::ResolvedPath(path) => self.pathed(path, deeper),
            Type::DynTrait(object) => object.traits.iter().flat_map(|each| self.pathed(&each.trait_, deeper)).collect(),
            Type::Generic(name) if name == Scope::OWN => self.me.clone(),
            Type::Generic(name) => match self.reading {
                Reading::Reached => self.bounded(name, depth + Scope::BOUND),
                Reading::Whole => BTreeSet::from([slice::from_ref(name)]),
            },
            Type::FunctionPointer(pointer) => match self.reading {
                Reading::Reached => {
                    self.every(pointer.sig.inputs.iter().map(|(_, taken)| taken).chain(&pointer.sig.output), deeper)
                }
                Reading::Whole => BTreeSet::new(),
            },
            Type::Tuple(each) => self.every(each, deeper),
            Type::Slice(inner)
            | Type::Array { type_: inner, .. }
            | Type::Pat { type_: inner, .. }
            | Type::RawPointer { type_: inner, .. }
            | Type::BorrowedRef { type_: inner, .. } => self.names(inner, deeper),
            Type::ImplTrait(bounds) => self.bounds(bounds, deeper),
            Type::QualifiedPath { name, self_type, .. } => self.associated(name, self_type, deeper),
            Type::Primitive(name) => BTreeSet::from([slice::from_ref(name)]),
            Type::Infer => BTreeSet::new(),
        }
    }

    fn every(&self, all: impl IntoIterator<Item = &'doc Type>, depth: usize) -> BTreeSet<&'doc [String]> {
        all.into_iter().flat_map(|said| self.names(said, depth)).collect()
    }

    pub(crate) fn bounds(&self, bounds: &'doc [GenericBound], depth: usize) -> BTreeSet<&'doc [String]> {
        let traits = bounds.iter().filter_map(|bound| match bound {
            GenericBound::TraitBound { trait_, .. } => Some(trait_),
            GenericBound::Outlives(_) | GenericBound::Use(_) => None,
        });
        traits.flat_map(|path| self.pathed(path, depth)).collect()
    }

    fn bounded(&self, name: &str, depth: usize) -> BTreeSet<&'doc [String]> {
        let params = self.generics.iter().flat_map(|held| &held.params).filter(|param| param.name == name);
        let inline = params.filter_map(|param| match &param.kind {
            GenericParamDefKind::Type { bounds, .. } => Some(bounds),
            GenericParamDefKind::Lifetime { .. } | GenericParamDefKind::Const { .. } => None,
        });
        let wheres = self.generics.iter().flat_map(|held| &held.where_predicates).filter_map(|held| match held {
            WherePredicate::BoundPredicate { type_: Type::Generic(bound), bounds, .. } if bound == name => Some(bounds),
            _ => None,
        });
        inline.chain(wheres).flat_map(|bounds| self.bounds(bounds, depth)).collect()
    }

    fn associated(&self, name: &str, of: &'doc Type, depth: usize) -> BTreeSet<&'doc [String]> {
        let mine = matches!(of, Type::Generic(own) if own == Scope::OWN);
        let named = self.own().filter(|item| mine && item.name.as_deref() == Some(name));
        let filled = named.filter_map(|item| match &item.inner {
            ItemEnum::AssocType { type_, bounds, .. } => Some((type_, bounds)),
            _ => None,
        });
        match filled.into_iter().next() {
            Some((Some(said), _)) => self.names(said, depth),
            Some((None, bounds)) => self.bounds(bounds, depth),
            None => match self.reading {
                Reading::Reached => self.names(of, depth),
                Reading::Whole => BTreeSet::new(),
            },
        }
    }

    fn pathed(&self, path: &'doc Path, depth: usize) -> BTreeSet<&'doc [String]> {
        let named = self.path(path.id);
        let ours = named
            .and_then(<[String]>::first)
            .is_some_and(|own| self.docs.iter().any(|doc| Scope::root(doc) == Some(own)));
        let inside = self.arguments(path.args.as_deref(), depth);
        match (self.reading, ours) {
            (Reading::Whole, false) if !inside.is_empty() => inside,
            (Reading::Whole, _) => named.into_iter().collect(),
            (Reading::Reached, _) => named.into_iter().chain(inside).collect(),
        }
    }

    fn root(doc: &Crate) -> Option<&String> {
        doc.index.get(&doc.root)?.name.as_ref()
    }

    fn arguments(&self, given: Option<&'doc GenericArgs>, depth: usize) -> BTreeSet<&'doc [String]> {
        match given {
            Some(GenericArgs::AngleBracketed { args, constraints }) => {
                let types = args.iter().filter_map(|arg| match arg {
                    GenericArg::Type(said) => Some(said),
                    GenericArg::Lifetime(_) | GenericArg::Const(_) | GenericArg::Infer => None,
                });
                let constrained = constraints.iter().flat_map(|constraint| match &constraint.binding {
                    AssocItemConstraintKind::Equality(Term::Type(said)) => self.names(said, depth),
                    AssocItemConstraintKind::Equality(Term::Constant(_)) => BTreeSet::new(),
                    AssocItemConstraintKind::Constraint(bounds) => self.bounds(bounds, depth),
                });
                self.every(types, depth).into_iter().chain(constrained).collect()
            }
            Some(GenericArgs::Parenthesized { inputs, output }) => self.every(inputs.iter().chain(output), depth),
            Some(GenericArgs::ReturnTypeNotation) | None => BTreeSet::new(),
        }
    }

    pub(crate) fn signatures(&self, owners: &BTreeSet<&'doc [String]>) -> Vec<Signature<'doc>> {
        let functions = self.own().filter_map(|item| match &item.inner {
            ItemEnum::Function(function) => {
                let spanned = item.span.as_ref();
                let at = spanned.map(|span| format!("{}:{}", span.filename.display(), span.begin.0));
                Some(self.signature(item.name.as_deref()?, at.unwrap_or_default(), function, owners))
            }
            _ => None,
        });
        functions.collect()
    }

    pub(crate) fn parts(&self, item: &'doc Item) -> BTreeSet<&'doc [String]> {
        let found = |ids: &[Id]| ids.iter().filter_map(|id| self.doc.index.get(id)).collect::<Vec<&'doc Item>>();
        let nested: Vec<&'doc Item> = match &item.inner {
            ItemEnum::Struct(Struct { kind: StructKind::Plain { fields, .. }, .. })
            | ItemEnum::Variant(Variant { kind: VariantKind::Struct { fields, .. }, .. }) => found(fields),
            ItemEnum::Struct(Struct { kind: StructKind::Tuple(fields), .. })
            | ItemEnum::Variant(Variant { kind: VariantKind::Tuple(fields), .. }) => {
                found(&fields.iter().flatten().copied().collect::<Vec<Id>>())
            }
            ItemEnum::Enum(chosen) => found(&chosen.variants),
            _ => Vec::new(),
        };
        let deeper = nested.into_iter().flat_map(|each| self.parts(each));
        match &item.inner {
            ItemEnum::StructField(said) => Scope { reading: Reading::Whole, ..self.clone() }.names(said, 0),
            _ => deeper.collect(),
        }
    }

    fn signature(
        &self,
        name: &'doc str,
        at: String,
        function: &'doc Function,
        owners: &BTreeSet<&'doc [String]>,
    ) -> Signature<'doc> {
        let generics = self.generics.iter().copied().chain([&function.generics]).collect();
        let here = Scope { generics, ..self.clone() };
        let output = here.every(&function.sig.output, 0);
        let inputs = || function.sig.inputs.iter().map(|(_, taken)| taken);
        let from = match function.sig.inputs.first() {
            Some((first, _)) if first == Scope::RECEIVER => owners.clone(),
            _ => here.every(inputs(), 0),
        };
        let whole = Scope { me: owners.clone(), reading: Reading::Whole, ..here };
        let (taken, given) = (whole.every(inputs(), 0), whole.every(&function.sig.output, 0));
        Signature { name, owners: owners.clone(), from, output, taken, given, at }
    }
}
