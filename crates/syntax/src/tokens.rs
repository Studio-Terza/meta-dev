use std::iter;

use pipeline::{Frontier, Measure, Walk, Walked};
use proc_macro2::{TokenStream, TokenTree};
use syn::Type;

#[derive(Debug)]
pub(crate) struct Tokens;

#[derive(Debug)]
struct Streams {
    pending: Vec<TokenStream>,
    seen: Vec<TokenStream>,
}

impl Tokens {
    pub(crate) fn streams(root: TokenStream) -> Vec<TokenStream> {
        Walk::walked(Streams { pending: vec![root], seen: Vec::new() })
    }

    pub(crate) fn bare(written: &Type) -> &Type {
        let peeled = iter::successors(Some(written), |layer| match layer {
            Type::Reference(reference) => Some(&*reference.elem),
            _ => None,
        });
        peeled.last().unwrap_or(written)
    }
}

impl Frontier for Streams {
    type Reached = Vec<TokenStream>;

    fn stepped(self) -> Walked<Streams, Vec<TokenStream>> {
        let Streams { mut pending, mut seen } = self;
        match pending.pop() {
            None => Walked::Reached(seen),
            Some(stream) => {
                let nested = stream.clone().into_iter().filter_map(|tree| match tree {
                    TokenTree::Group(group) => Some(group.stream()),
                    TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
                });
                pending.joining(nested.collect());
                seen.joining(vec![stream]);
                Walked::Going(Streams { pending, seen })
            }
        }
    }
}
