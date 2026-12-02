use proc_macro2::{TokenStream, TokenTree};
use syn::{Macro, TypeTraitObject};

use crate::finding::Found;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::style;
use crate::tokens::Tokens;

#[derive(Debug, Default)]
pub(crate) struct NoDyn {
    found: Vec<Found>,
}

impl NoDyn {
    const KEYWORD: &'static str = "dyn";

    fn written(tokens: TokenStream) -> Vec<Found> {
        Tokens::streams(tokens)
            .into_iter()
            .flatten()
            .filter_map(|tree| match tree {
                TokenTree::Ident(ident) if ident == NoDyn::KEYWORD => Some(NoDyn::flagged(ident.span())),
                TokenTree::Group(_) | TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
            })
            .collect()
    }

    fn flagged(span: proc_macro2::Span) -> Found {
        Found::spanned(
            span,
            "dyn trait object",
            "take a generic, return impl Trait, or list the known types in an enum",
        )
    }
}

#[derive::hooked]
impl Hooks for NoDyn {
    fn type_trait_object(&mut self, object: &TypeTraitObject) -> Descent {
        self.found.extend(object.dyn_token.map(|keyword| NoDyn::flagged(keyword.span)));
        Descent::Into
    }

    fn macro_called(&mut self, invocation: &Macro) -> Expanded {
        self.found.extend(NoDyn::written(invocation.tokens.clone()));
        Expanded::Nothing
    }
}

style!(
    NoDyn,
    All,
    "no dyn: every type is known at compile time, so code takes a generic, returns impl Trait or names an enum instead of a trait object"
);
