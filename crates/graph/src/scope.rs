use std::collections::BTreeSet;
use std::slice;

use rustdoc_types::{
    AssocItemConstraintKind, Crate, Function, GenericArg, GenericArgs, GenericBound, GenericParamDefKind, Generics, Id,
    Item, ItemEnum, Path, Struct, StructKind, Term, Type, Variant, VariantKind, WherePredicate,
};

use crate::{Named, Signature};

#[derive(Clone, Copy, Debug)]
enum Reading {
    Taken,
    Given,
    Whole,
}

#[derive(Clone, Copy, Debug)]
enum Home {
    Ours,
    Foreign,
}

#[derive(Clone, Copy, Debug)]
enum Own<'doc> {
    Nobody,
    Item(Id),
    Written(&'doc Type),
}

#[derive(Clone, Debug)]
pub(crate) struct Scope<'doc> {
    docs: &'doc [Crate],
    reading: Reading,
    doc: &'doc Crate,
    items: &'doc [Id],
    generics: Vec<&'doc Generics>,
    own: Own<'doc>,
    open: Vec<&'doc str>,
}

impl<'doc> Scope<'doc> {
    const OWN: &'static str = "Self";
    const RECEIVER: &'static str = "self";

    pub(crate) fn of(docs: &'doc [Crate], doc: &'doc Crate) -> Scope<'doc> {
        Scope {
            docs,
            reading: Reading::Given,
            doc,
            items: &[],
            generics: Vec::new(),
            own: Own::Nobody,
            open: Vec::new(),
        }
    }

    pub(crate) fn named(&self, own: Id, generics: &'doc Generics) -> Scope<'doc> {
        Scope { own: Own::Item(own), generics: vec![generics], ..self.clone() }
    }

    pub(crate) fn written(&self, own: &'doc Type, generics: &'doc Generics) -> Scope<'doc> {
        Scope { own: Own::Written(own), generics: vec![generics], ..self.clone() }
    }

    pub(crate) fn within(&self, items: &'doc [Id]) -> Scope<'doc> {
        Scope { items, ..self.clone() }
    }

    pub(crate) fn path(&self, id: Id) -> Option<Named<'doc>> {
        self.doc.paths.get(&id).map(|named| Named(&named.path))
    }

    pub(crate) fn owners(&self, said: &'doc Type) -> BTreeSet<Named<'doc>> {
        self.bearer(said).map_or_else(|| self.names(said), |own| BTreeSet::from([own]))
    }

    fn bearer(&self, said: &Type) -> Option<Named<'doc>> {
        match said {
            Type::ResolvedPath(path) => self.path(path.id),
            Type::BorrowedRef { type_: inner, .. } => self.bearer(inner),
            _ => None,
        }
    }

    fn me(&self) -> BTreeSet<Named<'doc>> {
        match (self.own, self.reading) {
            (Own::Nobody, _) => BTreeSet::new(),
            (Own::Item(id), _) => self.path(id).into_iter().collect(),
            (Own::Written(said), Reading::Taken | Reading::Given) => self.names(said),
            (Own::Written(said), Reading::Whole) => self.owners(said),
        }
    }

    fn own(&self) -> impl Iterator<Item = &'doc Item> {
        self.items.iter().filter_map(|id| self.doc.index.get(id))
    }

    fn names(&self, said: &'doc Type) -> BTreeSet<Named<'doc>> {
        match said {
            Type::ResolvedPath(path) => self.pathed(path),
            Type::DynTrait(object) => object.traits.iter().flat_map(|each| self.pathed(&each.trait_)).collect(),
            Type::Generic(name) if name == Scope::OWN => self.me(),
            Type::Generic(name) => match self.reading {
                Reading::Taken | Reading::Given => self.bounded(name),
                Reading::Whole => BTreeSet::from([Named(slice::from_ref(name))]),
            },
            Type::FunctionPointer(pointer) => match self.reading {
                Reading::Taken | Reading::Given => {
                    self.every(pointer.sig.inputs.iter().map(|(_, taken)| taken).chain(&pointer.sig.output))
                }
                Reading::Whole => BTreeSet::new(),
            },
            Type::Tuple(each) => self.every(each),
            Type::Slice(inner)
            | Type::Array { type_: inner, .. }
            | Type::Pat { type_: inner, .. }
            | Type::RawPointer { type_: inner, .. }
            | Type::BorrowedRef { type_: inner, .. } => self.names(inner),
            Type::ImplTrait(bounds) => match self.reading {
                Reading::Taken => self.standing(bounds),
                Reading::Given | Reading::Whole => self.bounds(bounds),
            },
            Type::QualifiedPath { name, self_type, .. } => self.associated(name, self_type),
            Type::Primitive(name) => BTreeSet::from([Named(slice::from_ref(name))]),
            Type::Infer => BTreeSet::new(),
        }
    }

    fn every(&self, all: impl IntoIterator<Item = &'doc Type>) -> BTreeSet<Named<'doc>> {
        all.into_iter().flat_map(|said| self.names(said)).collect()
    }

    pub(crate) fn bounds(&self, bounds: &'doc [GenericBound]) -> BTreeSet<Named<'doc>> {
        Scope::traits(bounds).flat_map(|path| self.pathed(path)).collect()
    }

    fn standing(&self, bounds: &'doc [GenericBound]) -> BTreeSet<Named<'doc>> {
        let read = |path: &'doc Path| match self.home(path.id) {
            Home::Ours => self.path(path.id).into_iter().collect(),
            Home::Foreign => self.pathed(path),
        };
        Scope::traits(bounds).flat_map(read).collect()
    }

    fn opened(&self, name: &'doc str) -> Option<Scope<'doc>> {
        let open = self.open.iter().copied().chain([name]).collect();
        (!self.open.contains(&name)).then(|| Scope { open, ..self.clone() })
    }

    fn traits(bounds: &'doc [GenericBound]) -> impl Iterator<Item = &'doc Path> {
        bounds.iter().filter_map(|bound| match bound {
            GenericBound::TraitBound { trait_, .. } => Some(trait_),
            GenericBound::Outlives(_) | GenericBound::Use(_) => None,
        })
    }

    fn bounded(&self, name: &'doc str) -> BTreeSet<Named<'doc>> {
        let params = self.generics.iter().flat_map(|held| &held.params).filter(|param| param.name == name);
        let inline = params.filter_map(|param| match &param.kind {
            GenericParamDefKind::Type { bounds, .. } => Some(bounds),
            GenericParamDefKind::Lifetime { .. } | GenericParamDefKind::Const { .. } => None,
        });
        let wheres = self.generics.iter().flat_map(|held| &held.where_predicates).filter_map(|held| match held {
            WherePredicate::BoundPredicate { type_: Type::Generic(bound), bounds, .. } if bound == name => Some(bounds),
            _ => None,
        });
        let within = self.opened(name);
        inline.chain(wheres).filter_map(|bounds| Some(within.as_ref()?.standing(bounds))).flatten().collect()
    }

    fn associated(&self, name: &'doc str, of: &'doc Type) -> BTreeSet<Named<'doc>> {
        let mine = matches!(of, Type::Generic(own) if own == Scope::OWN);
        let named = self.own().filter(|item| mine && item.name.as_deref() == Some(name));
        let filled = named.filter_map(|item| match &item.inner {
            ItemEnum::AssocType { type_, bounds, .. } => Some((type_, bounds)),
            _ => None,
        });
        match filled.into_iter().next() {
            Some((Some(said), _)) => self.names(said),
            Some((None, bounds)) => self.opened(name).map_or_default(|within| within.standing(bounds)),
            None => match self.reading {
                Reading::Taken | Reading::Given => self.names(of),
                Reading::Whole => BTreeSet::new(),
            },
        }
    }

    fn pathed(&self, path: &'doc Path) -> BTreeSet<Named<'doc>> {
        let named = self.path(path.id);
        let inside = self.arguments(path.args.as_deref());
        match (self.reading, self.home(path.id)) {
            (Reading::Whole, Home::Foreign) if !inside.is_empty() => inside,
            (Reading::Whole, _) => named.into_iter().collect(),
            (Reading::Taken | Reading::Given, _) => named.into_iter().chain(inside).collect(),
        }
    }

    fn home(&self, id: Id) -> Home {
        let first = self.path(id).and_then(|Named(spelled)| spelled.first());
        let ours = first.filter(|own| self.docs.iter().any(|doc| Scope::root(doc) == Some(own)));
        ours.map_or(Home::Foreign, |_own| Home::Ours)
    }

    fn root(doc: &Crate) -> Option<&String> {
        doc.index.get(&doc.root)?.name.as_ref()
    }

    fn arguments(&self, given: Option<&'doc GenericArgs>) -> BTreeSet<Named<'doc>> {
        match given {
            Some(GenericArgs::AngleBracketed { args, constraints }) => {
                let types = args.iter().filter_map(|arg| match arg {
                    GenericArg::Type(said) => Some(said),
                    GenericArg::Lifetime(_) | GenericArg::Const(_) | GenericArg::Infer => None,
                });
                let constrained = constraints.iter().flat_map(|constraint| match &constraint.binding {
                    AssocItemConstraintKind::Equality(Term::Type(said)) => self.names(said),
                    AssocItemConstraintKind::Equality(Term::Constant(_)) => BTreeSet::new(),
                    AssocItemConstraintKind::Constraint(bounds) => self.bounds(bounds),
                });
                self.every(types).into_iter().chain(constrained).collect()
            }
            Some(GenericArgs::Parenthesized { inputs, output }) => self.every(inputs.iter().chain(output)),
            Some(GenericArgs::ReturnTypeNotation) | None => BTreeSet::new(),
        }
    }

    pub(crate) fn signatures(&self, owners: &BTreeSet<Named<'doc>>) -> Vec<Signature<'doc>> {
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

    pub(crate) fn parts(&self, item: &'doc Item) -> BTreeSet<Named<'doc>> {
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
            ItemEnum::StructField(said) => Scope { reading: Reading::Whole, ..self.clone() }.names(said),
            _ => deeper.collect(),
        }
    }

    fn signature(
        &self,
        name: &'doc str,
        at: String,
        function: &'doc Function,
        owners: &BTreeSet<Named<'doc>>,
    ) -> Signature<'doc> {
        let generics = self.generics.iter().copied().chain([&function.generics]).collect();
        let here = Scope { generics, ..self.clone() };
        let output = here.every(&function.sig.output);
        let inputs = || function.sig.inputs.iter().map(|(_, taken)| taken);
        let from = match function.sig.inputs.first() {
            Some((first, _)) if first == Scope::RECEIVER => owners.clone(),
            _ => Scope { reading: Reading::Taken, ..here.clone() }.every(inputs()),
        };
        let whole = Scope { reading: Reading::Whole, ..here };
        let (taken, given) = (whole.every(inputs()), whole.every(&function.sig.output));
        Signature { name, owners: owners.clone(), from, output, taken, given, at }
    }
}
