use std::iter;

use pipeline::Measure;
use proc_macro2::TokenTree;
use syn::visit::{self, Visit};
use syn::{Attribute, GenericArgument, Generics, Meta, PathArguments, PathSegment, Type};

use crate::words::Words;

#[derive(Debug, Default)]
pub(crate) struct Typed<'node>(Vec<&'node Type>);

impl<'node> Visit<'node> for Typed<'node> {
    fn visit_type(&mut self, ty: &'node Type) {
        self.0.joining(vec![ty]);
        visit::visit_type(self, ty);
    }
}

impl<'node> Typed<'node> {
    pub(crate) fn within(ty: &'node Type) -> Vec<&'node Type> {
        let mut typed = Typed::default();
        typed.visit_type(ty);
        typed.0
    }

    pub(crate) fn bounds(generics: &'node Generics) -> Vec<&'node Type> {
        let mut typed = Typed::default();
        typed.visit_generics(generics);
        typed.0
    }

    pub(crate) fn last(ty: &'node Type) -> Option<&'node PathSegment> {
        match ty {
            Type::Path(path) => path.path.segments.last(),
            _ => None,
        }
    }

    pub(crate) fn arguments(segment: &'node PathSegment) -> impl Iterator<Item = &'node Type> {
        let listed = match &segment.arguments {
            PathArguments::AngleBracketed(angled) => Some(&angled.args),
            PathArguments::None | PathArguments::Parenthesized(_) => None,
        };
        listed.into_iter().flatten().filter_map(|argument| match argument {
            GenericArgument::Type(ty) => Some(ty),
            _ => None,
        })
    }

    pub(crate) fn peeled(ty: &'node Type) -> &'node Type {
        let layers = iter::successors(Some(ty), |layer| {
            let wrapper = Typed::last(layer).filter(|last| last.ident == "Option" || last.ident == "Result")?;
            Typed::arguments(wrapper).next()
        });
        layers.last().unwrap_or(ty)
    }

    pub(crate) fn derived(attributes: &[Attribute], names: &[&str]) -> Option<Words> {
        let deriving = attributes.iter().filter(|attribute| attribute.path().is_ident("derive"));
        let derives = deriving.filter_map(|attribute| match &attribute.meta {
            Meta::List(list) => Some(list.tokens.clone()),
            Meta::Path(_) | Meta::NameValue(_) => None,
        });
        let colon = |tree: &TokenTree| matches!(tree, TokenTree::Punct(mark) if mark.as_char() == ':');
        let wanted = |tree: &TokenTree| names.iter().any(|name| matches!(tree, TokenTree::Ident(only) if only == name));
        let mut paired =
            derives.flat_map(|listed| iter::once(None).chain(listed.clone().into_iter().map(Some)).zip(listed));
        paired.find(|(before, tree)| wanted(tree) && !before.as_ref().is_some_and(colon)).map(|_named| Words)
    }
}
