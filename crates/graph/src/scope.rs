use std::collections::BTreeSet;
use std::slice;

use rustdoc_types::{
    AssocItemConstraintKind, Crate, Function, GenericArg, GenericArgs, GenericBound, GenericParamDefKind, Generics, Id,
    Impl, Item, ItemEnum, Path, Struct, StructKind, Term, Type, Variant, VariantKind, WherePredicate,
};

use crate::{Borne, Documented, Named, Place, Raws, Signature};

#[derive(Clone, Copy, Debug)]
enum Reading {
    Taken,
    Given,
    Whole,
    Spelled,
    Vouched,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Standin<'doc>(&'doc str);

#[derive(Clone, Debug)]
pub(crate) struct Scope<'doc> {
    docs: &'doc [Documented],
    reading: Reading,
    documented: &'doc Documented,
    doc: &'doc Crate,
    items: &'doc [Id],
    generics: Vec<&'doc Generics>,
    own: Own<'doc>,
    worn: Option<&'doc Path>,
    open: Vec<Standin<'doc>>,
}

impl<'doc> Scope<'doc> {
    const OWN: &'static str = "Self";
    const RECEIVER: &'static str = "self";

    pub(crate) fn of(docs: &'doc [Documented], documented: &'doc Documented) -> Scope<'doc> {
        Scope {
            docs,
            reading: Reading::Given,
            documented,
            doc: &documented.doc,
            items: &[],
            generics: Vec::new(),
            own: Own::Nobody,
            worn: None,
            open: Vec::new(),
        }
    }

    pub(crate) fn named(&self, own: Id, generics: &'doc Generics) -> Scope<'doc> {
        Scope { own: Own::Item(own), generics: vec![generics], ..self.clone() }
    }

    pub(crate) fn written(&self, written: &'doc Impl) -> Scope<'doc> {
        let foreign = |path: &&Path| matches!(self.home(path.id), Home::Foreign);
        let worn = written.trait_.as_ref().filter(foreign);
        Scope { own: Own::Written(&written.for_), worn, generics: vec![&written.generics], ..self.clone() }
    }

    pub(crate) fn within(&self, items: &'doc [Id]) -> Scope<'doc> {
        Scope { items, ..self.clone() }
    }

    pub(crate) fn path(&self, id: Id) -> Option<Named<'doc>> {
        self.doc.paths.get(&id).map(|named| Named::Path(&named.path))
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
            (Own::Written(said), Reading::Taken | Reading::Given | Reading::Spelled) => self.names(said),
            (Own::Written(said), Reading::Whole | Reading::Vouched) => self.owners(said),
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
                Reading::Taken | Reading::Given => self.bounded(Standin(name)),
                Reading::Whole => BTreeSet::from([Named::Path(slice::from_ref(name))]),
                Reading::Spelled => BTreeSet::new(),
                Reading::Vouched => self.vouching(Standin(name)),
            },
            Type::FunctionPointer(pointer) => match self.reading {
                Reading::Taken | Reading::Given | Reading::Spelled => {
                    self.every(pointer.sig.inputs.iter().map(|(_, taken)| taken).chain(&pointer.sig.output))
                }
                Reading::Whole | Reading::Vouched => BTreeSet::new(),
            },
            Type::Tuple(each) if each.is_empty() => BTreeSet::from([Named::Unit]),
            Type::Tuple(each) => self.every(each),
            Type::Slice(inner)
            | Type::Array { type_: inner, .. }
            | Type::Pat { type_: inner, .. }
            | Type::RawPointer { type_: inner, .. }
            | Type::BorrowedRef { type_: inner, .. } => self.names(inner),
            Type::ImplTrait(bounds) => match self.reading {
                Reading::Taken => self.standing(bounds),
                Reading::Given | Reading::Whole | Reading::Spelled | Reading::Vouched => self.bounds(bounds),
            },
            Type::QualifiedPath { name, self_type, .. } => self.associated(Standin(name), self_type),
            Type::Primitive(name) => BTreeSet::from([Named::Path(slice::from_ref(name))]),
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

    fn opened(&self, name: Standin<'doc>) -> Option<Scope<'doc>> {
        let open = self.open.iter().copied().chain([name]).collect();
        (!self.open.contains(&name)).then(|| Scope { open, ..self.clone() })
    }

    fn traits(bounds: impl IntoIterator<Item = &'doc GenericBound>) -> impl Iterator<Item = &'doc Path> {
        bounds.into_iter().filter_map(|bound| match bound {
            GenericBound::TraitBound { trait_, .. } => Some(trait_),
            GenericBound::Outlives(_) | GenericBound::Use(_) => None,
        })
    }

    fn bounded(&self, name: Standin<'doc>) -> BTreeSet<Named<'doc>> {
        let within = self.opened(name);
        self.limits(name).filter_map(|bounds| Some(within.as_ref()?.standing(bounds))).flatten().collect()
    }

    fn vouching(&self, name: Standin<'doc>) -> BTreeSet<Named<'doc>> {
        let ours = self.limits(name).flat_map(Scope::traits).filter(|path| matches!(self.home(path.id), Home::Ours));
        ours.filter_map(|path| self.path(path.id)).collect()
    }

    pub(crate) fn borne(&self, item: &'doc Item, written: &'doc Impl) -> Vec<Borne<'doc>> {
        let ours = written.trait_.as_ref().filter(|path| matches!(self.home(path.id), Home::Ours));
        let whole = Scope { reading: Reading::Whole, ..self.clone() }.names(&written.for_);
        let bare: Vec<Named<'doc>> = whole.into_iter().filter(|name| name.raw().is_some()).collect();
        let borne = ours.and_then(|path| self.path(path.id)).into_iter().flat_map(|worn| {
            bare.iter().map(move |bearer| {
                let leans = match bearer {
                    Named::Path([name]) => self.vouching(Standin(name)),
                    Named::Path(_) | Named::Unit => BTreeSet::new(),
                };
                Borne { worn, bearer: *bearer, leans, at: Scope::place(item) }
            })
        });
        borne.collect()
    }

    fn place(item: &Item) -> Place {
        Place(item.span.as_ref().map_or_default(|span| format!("{}:{}", span.filename.display(), span.begin.0)))
    }

    fn limits(&self, name: Standin<'doc>) -> impl Iterator<Item = &'doc Vec<GenericBound>> {
        let declared = self.generics.iter().flat_map(|held| &held.params);
        let params = declared.filter(move |param| Standin(&param.name) == name);
        let inline = params.filter_map(|param| match &param.kind {
            GenericParamDefKind::Type { bounds, .. } => Some(bounds),
            GenericParamDefKind::Lifetime { .. } | GenericParamDefKind::Const { .. } => None,
        });
        let wheres = self.generics.iter().flat_map(|held| &held.where_predicates).filter_map(move |held| match held {
            WherePredicate::BoundPredicate { type_: Type::Generic(bound), bounds, .. } if Standin(bound) == name => {
                Some(bounds)
            }
            _ => None,
        });
        inline.chain(wheres)
    }

    fn associated(&self, name: Standin<'doc>, of: &'doc Type) -> BTreeSet<Named<'doc>> {
        let mine = matches!(of, Type::Generic(own) if own == Scope::OWN);
        let named = self.own().filter(|item| mine && item.name.as_deref().map(Standin) == Some(name));
        let filled = named.filter_map(|item| match &item.inner {
            ItemEnum::AssocType { type_, bounds, .. } => Some((type_, bounds)),
            _ => None,
        });
        match filled.into_iter().next() {
            Some((Some(said), _)) => self.names(said),
            Some((None, bounds)) => self.opened(name).map_or_default(|within| within.standing(bounds)),
            None => match self.reading {
                Reading::Taken | Reading::Given => self.names(of),
                Reading::Whole | Reading::Spelled | Reading::Vouched => BTreeSet::new(),
            },
        }
    }

    fn pathed(&self, path: &'doc Path) -> BTreeSet<Named<'doc>> {
        let named = self.path(path.id);
        let inside = self.arguments(path.args.as_deref());
        match (self.reading, self.home(path.id)) {
            (Reading::Whole | Reading::Vouched, Home::Foreign) if !inside.is_empty() => inside,
            (Reading::Whole | Reading::Vouched, _) => named.into_iter().collect(),
            (Reading::Taken | Reading::Given | Reading::Spelled, _) => named.into_iter().chain(inside).collect(),
        }
    }

    fn home(&self, id: Id) -> Home {
        let first = self.doc.paths.get(&id).and_then(|named| named.path.first());
        let roots = || self.docs.iter().filter_map(|each| each.doc.index.get(&each.doc.root)?.name.as_ref());
        first.filter(|own| roots().any(|root| root == *own)).map_or(Home::Foreign, |_own| Home::Ours)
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
            ItemEnum::Function(function) => self.signature(item, function, owners),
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
        item: &'doc Item,
        function: &'doc Function,
        owners: &BTreeSet<Named<'doc>>,
    ) -> Option<Signature<'doc>> {
        let name = item.name.as_deref()?;
        let generics = self.generics.iter().copied().chain([&function.generics]).collect();
        let here = Scope { generics, ..self.clone() };
        let output = here.every(&function.sig.output);
        let inputs = || function.sig.inputs.iter().map(|(_, taken)| taken);
        let from = match function.sig.inputs.first() {
            Some((first, _)) if first == Scope::RECEIVER => owners.clone(),
            _ => Scope { reading: Reading::Taken, ..here.clone() }.every(inputs()),
        };
        let raws = here.raws(function, owners);
        let whole = Scope { reading: Reading::Whole, ..here };
        let (taken, given) = (whole.every(inputs()), whole.every(&function.sig.output));
        Some(Signature { name, owners: owners.clone(), from, output, taken, given, raws, at: Scope::place(item) })
    }

    fn raws(&self, function: &'doc Function, owners: &BTreeSet<Named<'doc>>) -> Raws<'doc> {
        let spelled = Scope { reading: Reading::Spelled, ..self.clone() };
        let vouched = Scope { reading: Reading::Vouched, ..self.clone() };
        let inputs = || function.sig.inputs.iter().map(|(_, taken)| taken);
        let stated: Vec<&'doc GenericBound> = Scope::bounding(&function.generics).collect();
        let asked = inputs().flat_map(|said| match said {
            Type::ImplTrait(bounds) => bounds.as_slice(),
            _ => &[],
        });
        let called = Scope::traits(stated.iter().copied().chain(asked)).flat_map(|path| match path.args.as_deref() {
            Some(GenericArgs::Parenthesized { inputs: told, .. }) => told.as_slice(),
            _ => &[],
        });
        let pointed = inputs().filter_map(|said| match said {
            Type::FunctionPointer(pointer) => Some(pointer.sig.inputs.iter().map(|(_, told)| told)),
            _ => None,
        });
        let own = match self.own {
            Own::Written(said) => spelled.names(said),
            Own::Nobody | Own::Item(_) => BTreeSet::new(),
        };
        let chosen = self.worn.map(|path| &spelled.arguments(path.args.as_deref()) | &own);
        let judged = |named: BTreeSet<Named<'doc>>| {
            let raw = named.into_iter().filter(|name| name.raw().is_some());
            raw.filter(|name| chosen.as_ref().is_none_or(|ours| ours.contains(name))).collect()
        };
        let bounded = Scope::traits(stated.iter().copied()).flat_map(|path| spelled.pathed(path));
        let given = vouched.every(function.sig.output.iter().map(|said| self.fulfilled(said)));
        let owned = owners.iter().any(|owner| owner.raw().is_none());
        let received = owned && function.sig.inputs.first().is_some_and(|(first, _)| first == Scope::RECEIVER);
        Raws {
            charter: self.documented.charter,
            worn: self.worn.and_then(|path| self.path(path.id)),
            taken: judged(spelled.every(inputs()).into_iter().chain(bounded).collect()),
            out: judged(spelled.every(function.sig.output.iter().chain(called).chain(pointed.flatten()))),
            made: if received { &given & owners } else { given },
        }
    }

    fn bounding(generics: &'doc Generics) -> impl Iterator<Item = &'doc GenericBound> {
        let inline = generics.params.iter().filter_map(|param| match &param.kind {
            GenericParamDefKind::Type { bounds, is_synthetic: false, .. } => Some(bounds),
            _ => None,
        });
        let wheres = generics.where_predicates.iter().filter_map(|held| match held {
            WherePredicate::BoundPredicate { bounds, .. } => Some(bounds),
            _ => None,
        });
        inline.chain(wheres).flatten()
    }

    fn fulfilled(&self, said: &'doc Type) -> &'doc Type {
        match said {
            Type::ResolvedPath(path) if self.path(path.id).is_some_and(|named| named.fallible().is_some()) => {
                match path.args.as_deref() {
                    Some(GenericArgs::AngleBracketed { args, .. }) => match args.first() {
                        Some(GenericArg::Type(held)) => held,
                        _ => said,
                    },
                    _ => said,
                }
            }
            _ => said,
        }
    }
}
