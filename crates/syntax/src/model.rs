use std::{mem, vec};

use file_ports::Text;
use invariants::Ignoring;
use number_ports::Ordinal;
use pipeline::Measure;
use proc_macro2::{Ident, TokenTree};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Attribute as RawAttribute, Expr, ExprLit, Field as RawField, FnArg, GenericParam, Generics as RawGenerics, ItemUse,
    Lit, Meta as RawMeta, Pat, Path as RawPath, ReturnType, Signature as RawSignature, Token, TraitBound,
    Type as RawType, TypeArray, TypeReference, TypeSlice, TypeTuple, UseTree, Visibility,
};

use crate::claims::{Kind, Mark, Step};
use crate::finding::Line;
use crate::ignored::Ignored;
use crate::known::Known;
use crate::named::Named;
use crate::spelling::{Rooting, Spelling};
use crate::standard::Standard;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    Exported,
    Internal,
}

#[derive(Clone, Debug)]
pub(crate) struct Word {
    pub named: Named,
    pub line: Line,
}

#[derive(Clone, Debug)]
pub(crate) enum Constructor {
    Named(Spelling),
    Builtin(Standard),
}

#[derive(Clone, Debug)]
pub(crate) struct Leaf {
    pub address: Vec<Step>,
    pub made: Constructor,
    pub spoken: Kind,
}

#[derive(Clone, Debug)]
pub(crate) struct Leaves {
    pub written: Vec<Leaf>,
    pub line: Line,
}

#[derive(Clone, Debug)]
pub(crate) struct Generics {
    pub names: Vec<Named>,
    pub bounds: Leaves,
}

#[derive(Clone, Debug)]
pub(crate) struct Header {
    pub word: Word,
    pub generics: Generics,
}

#[derive(Clone, Debug)]
pub(crate) struct Field {
    pub leaves: Leaves,
    pub reach: Reach,
    pub line: Line,
}

#[derive(Clone, Debug)]
pub(crate) struct Taken {
    pub binding: Option<Named>,
    pub leaves: Leaves,
    pub line: Line,
}

#[derive(Clone, Debug)]
pub(crate) struct Signature {
    pub header: Header,
    pub receiver: Mark,
    pub taken: Vec<Taken>,
    pub given: Option<Leaves>,
}

#[derive(Clone, Debug)]
pub(crate) struct Meta {
    pub path: Spelling,
    pub text: Option<Named>,
}

#[derive(Clone, Debug)]
pub(crate) struct Attribute {
    pub known: Option<Known>,
    pub line: Line,
    pub metas: Vec<Meta>,
    pub quoted: Option<Named>,
}

#[derive(Clone, Debug)]
pub(crate) struct Attributes(Vec<Attribute>);

#[derive(Clone, Debug)]
pub(crate) enum Bound {
    Named(Named),
    Whole,
}

#[derive(Clone, Debug)]
pub(crate) struct Import {
    pub spelling: Spelling,
    pub bound: Bound,
}

#[derive(Clone, Debug)]
pub(crate) struct Imports(Vec<Import>);

#[derive(Clone, Debug)]
struct Branch {
    path: Vec<Word>,
    bound: Option<Bound>,
}

#[derive(Clone, Debug)]
struct Branches(Vec<Branch>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Written {
    Constant,
    Flag,
    Number,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Assigned {
    Local,
    Held,
}

#[derive(Debug)]
struct Pathing {
    spoken: Kind,
    borrows: Vec<Mark>,
    above: Vec<Ordinal>,
    beside: Ordinal,
    found: Vec<Leaf>,
}

impl Reach {
    pub(crate) fn and(self, inner: Reach) -> Reach {
        match self {
            Reach::Exported => inner,
            Reach::Internal => Reach::Internal,
        }
    }
}

impl From<&Visibility> for Reach {
    fn from(visibility: &Visibility) -> Reach {
        match visibility {
            Visibility::Public(_) => Reach::Exported,
            Visibility::Restricted(_) | Visibility::Inherited => Reach::Internal,
        }
    }
}

impl From<&Ident> for Word {
    fn from(ident: &Ident) -> Word {
        Word { named: Named::from(ident), line: Line::from(ident.span()) }
    }
}

impl Pathing {
    fn leaves(spoken: Kind, line: Line, walk: impl FnOnce(&mut Pathing)) -> Leaves {
        let mut pathing =
            Pathing { spoken, borrows: Vec::new(), above: Vec::new(), beside: Ordinal::default(), found: Vec::new() };
        walk(&mut pathing);
        Leaves { written: pathing.found, line }
    }

    fn entered(&mut self, made: Constructor, within: impl FnOnce(&mut Pathing)) {
        let spoken = mem::replace(&mut self.spoken, Kind::Type);
        let borrows = mem::take(&mut self.borrows);
        let beside = mem::take(&mut self.beside);
        self.above.joining(vec![beside]);
        let spots = self.above.iter().copied().map(Step::Spot);
        let address = spots.chain(borrows.into_iter().map(Step::Marked)).collect();
        self.found.joining(vec![Leaf { address, made, spoken }]);
        within(self);
        self.above.pop();
        self.beside = beside.next();
    }
}

impl<'node> Visit<'node> for Pathing {
    fn visit_type_reference(&mut self, borrowed: &'node TypeReference) {
        self.borrows.joining(vec![borrowed.mutability.map_or(Mark::Borrowed, |_mutable| Mark::Mutated)]);
        visit::visit_type_reference(self, borrowed);
        self.borrows = Vec::new();
    }

    fn visit_path(&mut self, written: &'node RawPath) {
        self.entered(Constructor::Named(Spelling::from(written)), |within| visit::visit_path(within, written));
    }

    fn visit_type_tuple(&mut self, written: &'node TypeTuple) {
        let built = if written.elems.is_empty() { Standard::Unit } else { Standard::Tuple };
        self.entered(Constructor::Builtin(built), |within| visit::visit_type_tuple(within, written));
    }

    fn visit_type_slice(&mut self, written: &'node TypeSlice) {
        self.entered(Constructor::Builtin(Standard::Slice), |within| visit::visit_type_slice(within, written));
    }

    fn visit_type_array(&mut self, written: &'node TypeArray) {
        self.entered(Constructor::Builtin(Standard::Array), |within| within.visit_type(&written.elem));
    }

    fn visit_trait_bound(&mut self, bound: &'node TraitBound) {
        self.spoken = Kind::Trait;
        visit::visit_trait_bound(self, bound);
    }
}

impl From<&RawType> for Leaves {
    fn from(ty: &RawType) -> Leaves {
        Pathing::leaves(Kind::Type, Line::from(ty.span()), |written| written.visit_type(ty))
    }
}

impl From<&RawPath> for Leaves {
    fn from(worn: &RawPath) -> Leaves {
        Pathing::leaves(Kind::Trait, Line::from(worn.span()), |written| written.visit_path(worn))
    }
}

impl From<&RawGenerics> for Generics {
    fn from(generics: &RawGenerics) -> Generics {
        let names = generics.params.iter().filter_map(|parameter| match parameter {
            GenericParam::Type(taken) => Some(Named::from(&taken.ident)),
            GenericParam::Const(taken) => Some(Named::from(&taken.ident)),
            GenericParam::Lifetime(_) => None,
        });
        Generics {
            names: names.collect(),
            bounds: Pathing::leaves(Kind::Type, Line::from(generics.span()), |written| {
                written.visit_generics(generics);
            }),
        }
    }
}

impl From<&RawField> for Field {
    fn from(field: &RawField) -> Field {
        Field {
            leaves: Leaves::from(&field.ty),
            reach: Reach::from(&field.vis),
            line: Line::from(field.ident.as_ref().map_or_else(|| field.ty.span(), Ident::span)),
        }
    }
}

impl From<Option<&FnArg>> for Mark {
    fn from(first: Option<&FnArg>) -> Mark {
        match first {
            Some(FnArg::Receiver(receiver)) => match (&receiver.reference, &receiver.mutability) {
                (None, _) => Mark::Consumed,
                (Some(_), None) => Mark::Observed,
                (Some(_), Some(_)) => Mark::Transitioned,
            },
            Some(FnArg::Typed(_)) | None => Mark::Detached,
        }
    }
}

impl From<&RawSignature> for Signature {
    fn from(signature: &RawSignature) -> Signature {
        let taken = signature.inputs.iter().filter_map(|input| match input {
            FnArg::Typed(typed) => Some(Taken {
                binding: match &*typed.pat {
                    Pat::Ident(bound) => Some(Named::from(&bound.ident)),
                    _ => None,
                },
                leaves: Leaves::from(&*typed.ty),
                line: Line::from(typed.pat.span()),
            }),
            FnArg::Receiver(_) => None,
        });
        Signature {
            header: Header { word: Word::from(&signature.ident), generics: Generics::from(&signature.generics) },
            receiver: Mark::from(signature.inputs.first()),
            taken: taken.collect(),
            given: match &signature.output {
                ReturnType::Type(_, returned) => Some(Leaves::from(&**returned)),
                ReturnType::Default => None,
            },
        }
    }
}

impl From<&RawMeta> for Meta {
    fn from(meta: &RawMeta) -> Meta {
        let text = match meta {
            RawMeta::NameValue(pair) => match &pair.value {
                Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) => Some(Named::from(text.value().as_str())),
                _ => None,
            },
            RawMeta::Path(_) | RawMeta::List(_) => None,
        };
        Meta { path: Spelling::from(meta.path()), text }
    }
}

impl From<&RawAttribute> for Attribute {
    fn from(attribute: &RawAttribute) -> Attribute {
        let metas = attribute.parse_args_with(Punctuated::<RawMeta, Token![,]>::parse_terminated);
        let tokens = match &attribute.meta {
            RawMeta::List(list) => Some(list.tokens.clone()),
            RawMeta::Path(_) | RawMeta::NameValue(_) => None,
        };
        let quoted = tokens.into_iter().flatten().find_map(|tree| match tree {
            TokenTree::Literal(literal) => match Lit::new(literal) {
                Lit::Str(text) => Some(Named::from(text.value().as_str())),
                _ => None,
            },
            TokenTree::Group(_) | TokenTree::Ident(_) | TokenTree::Punct(_) => None,
        });
        Attribute {
            known: Spelling::from(attribute.path()).last().and_then(Named::known),
            line: Line::from(attribute.span()),
            metas: metas.ignoring(Ignored::Unparsed).map_or_default(|each| each.iter().map(Meta::from).collect()),
            quoted,
        }
    }
}

impl From<&[RawAttribute]> for Attributes {
    fn from(attributes: &[RawAttribute]) -> Attributes {
        Attributes(attributes.iter().map(Attribute::from).collect())
    }
}

impl Attributes {
    pub(crate) fn worn(&self, wanted: Known) -> impl Iterator<Item = &Attribute> {
        self.0.iter().filter(move |attribute| attribute.known == Some(wanted))
    }

    pub(crate) fn listed(&self, wanted: Known) -> impl Iterator<Item = &Spelling> {
        self.worn(wanted).flat_map(|attribute| attribute.metas.iter().map(|meta| &meta.path))
    }

    pub(crate) fn opening(&self, otherwise: Line) -> Line {
        self.0.first().map_or(otherwise, |first| first.line)
    }

    pub(crate) fn marks(&self) -> impl Iterator<Item = Mark> {
        self.0.iter().filter_map(|attribute| match attribute.known? {
            Known::Test => Some(Mark::Tested),
            Known::ProcMacro | Known::ProcMacroAttribute => Some(Mark::Expanding),
            Known::ProcMacroDerive => Some(Mark::Deriving),
            _worn => None,
        })
    }
}

impl From<&UseTree> for Branches {
    fn from(tree: &UseTree) -> Branches {
        let kept = |ident: &Ident| Some(Word::from(ident)).filter(|word| word.named.known() != Some(Known::Own));
        match tree {
            UseTree::Path(segment) => {
                let deeper = Branches::from(&*segment.tree).0.into_iter().map(|branch| Branch {
                    path: [Word::from(&segment.ident)].into_iter().chain(branch.path).collect(),
                    bound: branch.bound,
                });
                Branches(deeper.collect())
            }
            UseTree::Group(group) => Branches(group.items.iter().flat_map(|item| Branches::from(item).0).collect()),
            UseTree::Name(name) => {
                Branches(vec![Branch { path: kept(&name.ident).into_iter().collect(), bound: None }])
            }
            UseTree::Rename(rename) => Branches(vec![Branch {
                path: kept(&rename.ident).into_iter().collect(),
                bound: Some(Bound::Named(Named::from(&rename.rename))),
            }]),
            UseTree::Glob(_) => Branches(vec![Branch { path: Vec::new(), bound: Some(Bound::Whole) }]),
        }
    }
}

impl From<&ItemUse> for Imports {
    fn from(item: &ItemUse) -> Imports {
        let imported = Branches::from(&item.tree).0.into_iter().filter_map(|branch| {
            let last = branch.path.last().map(|word| Bound::Named(word.named.clone()));
            let line = branch.path.last().map_or_else(|| Line::from(item.use_token.span), |word| word.line);
            let names = branch.path.into_iter().map(|word| word.named).collect();
            let spelling = Spelling { names, rooting: Rooting::from(item.leading_colon), line };
            Some(Import { spelling, bound: branch.bound.or(last)? })
        });
        Imports(imported.collect())
    }
}

impl IntoIterator for Imports {
    type Item = Import;
    type IntoIter = vec::IntoIter<Import>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl From<&Lit> for Written {
    fn from(literal: &Lit) -> Written {
        match literal {
            Lit::Bool(_) => Written::Flag,
            Lit::Int(_) | Lit::Float(_) | Lit::Byte(_) => Written::Number,
            _ => Written::Text,
        }
    }
}

impl From<&Expr> for Assigned {
    fn from(place: &Expr) -> Assigned {
        match place {
            Expr::Field(field) => Assigned::from(&*field.base),
            Expr::Index(index) => Assigned::from(&*index.expr),
            Expr::Paren(paren) => Assigned::from(&*paren.expr),
            Expr::Path(path) => match path.path.get_ident().map(|ident| Named::from(ident).known()) {
                Some(Some(Known::Own)) | None => Assigned::Held,
                Some(_) => Assigned::Local,
            },
            _ => Assigned::Held,
        }
    }
}

impl From<&Named> for Text {
    fn from(named: &Named) -> Text {
        Text::told(named)
    }
}
