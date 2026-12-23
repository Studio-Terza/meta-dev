use invariants::Ignoring;
use proc_macro2::{TokenStream, TokenTree};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::{Attribute, Meta, MetaList, Token};

use crate::ignored::Ignored;
use crate::known::{Known, Role};
use crate::tokens::Tokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gate {
    Entered,
    Skipped,
}

impl Gate {
    pub(crate) fn of(attributes: &[Attribute]) -> Gate {
        let conditional = attributes.iter().filter(|candidate| Known::of(candidate.path()) == Some(Known::Cfg));
        let conditions = conditional.filter_map(|cfg| cfg.parse_args::<Meta>().ignoring(Ignored::Unparsed));
        let mut gates = conditions.map(|condition| Gate::of_condition(&condition));
        gates.find(|gate| *gate == Gate::Skipped).unwrap_or(Gate::Entered)
    }

    pub(crate) fn only(self, wanted: Gate) -> Option<Gate> {
        Some(self).filter(|gate| *gate == wanted)
    }

    pub(crate) fn and(self, inner: Gate) -> Gate {
        self.only(Gate::Entered).map_or(Gate::Skipped, |_entered| inner)
    }

    fn of_condition(condition: &Meta) -> Gate {
        match condition {
            Meta::Path(path) => match Known::of(path) {
                Some(Known::Test) => Gate::Skipped,
                Some(_) | None => Gate::Entered,
            },
            Meta::List(list) => list
                .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
                .ignoring(Ignored::Unparsed)
                .map_or(Gate::Entered, |nested| Gate::joined(list, &nested)),
            Meta::NameValue(_) => Gate::Entered,
        }
    }

    fn joined(list: &MetaList, nested: &Punctuated<Meta, Token![,]>) -> Gate {
        let gates: Vec<Gate> = nested.iter().map(Gate::of_condition).collect();
        Gate::deciding(list)
            .and_then(|deciding| gates.iter().find(|gate| **gate == deciding).or(gates.first()))
            .copied()
            .unwrap_or(Gate::Entered)
    }

    fn deciding(list: &MetaList) -> Option<Gate> {
        match Known::of(&list.path)? {
            Known::All => Some(Gate::Skipped),
            Known::Any => Some(Gate::Entered),
            _other => None,
        }
    }
}

#[derive(Debug)]
pub(crate) struct TestMark;

impl TestMark {
    pub(crate) fn among(attributes: &[Attribute]) -> Option<&Attribute> {
        attributes.iter().find(|marked| Known::of(marked.path()).and_then(Known::role) == Some(Role::Testing))
    }

    pub(crate) fn written(tokens: TokenStream) -> Vec<Attribute> {
        Tokens::streams(tokens)
            .into_iter()
            .flat_map(|stream| {
                let trees: Vec<TokenTree> = stream.into_iter().collect();
                let pairs = trees.iter().zip(trees.iter().skip(1));
                pairs.filter_map(|(mark, body)| TestMark::attribute(mark, body)).collect::<Vec<Attribute>>()
            })
            .collect()
    }

    fn attribute(mark: &TokenTree, body: &TokenTree) -> Option<Attribute> {
        let written = TokenStream::from_iter([mark.clone(), body.clone()]);
        Attribute::parse_outer.parse2(written).ignoring(Ignored::Unparsed).and_then(|parsed| parsed.into_iter().next())
    }
}
