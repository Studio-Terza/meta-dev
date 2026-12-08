use std::iter;

use pipeline::{Frontier, Measure, Walk, Walked};
use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use syn::Type;

#[derive(Debug)]
pub(crate) struct Tokens;

#[derive(Debug)]
pub(crate) enum Rebuilt {
    Leaf(TokenTree),
    Kept(TokenStream),
    Nested(Delimiter, TokenStream),
    Spliced(TokenStream),
}

#[derive(Debug)]
enum Wrap {
    Root,
    Group(Delimiter),
    Splice,
}

#[derive(Debug)]
struct Frame {
    pending: std::vec::IntoIter<Rebuilt>,
    done: Vec<TokenTree>,
    wrap: Wrap,
}

#[derive(Debug)]
struct Streams {
    pending: Vec<TokenStream>,
    seen: Vec<TokenStream>,
}

#[derive(Debug)]
struct Building<L> {
    stack: Vec<Frame>,
    level: L,
}

impl Tokens {
    pub(crate) fn streams(root: TokenStream) -> Vec<TokenStream> {
        Walk::walked(Streams { pending: vec![root], seen: Vec::new() })
    }

    pub(crate) fn rebuilt(root: TokenStream, level: impl Fn(Vec<TokenTree>) -> Vec<Rebuilt>) -> TokenStream {
        let first = Building::opened(&level, root, Wrap::Root);
        Walk::walked(Building { stack: vec![first], level })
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

impl<L: Fn(Vec<TokenTree>) -> Vec<Rebuilt>> Building<L> {
    fn opened(level: &L, stream: TokenStream, wrap: Wrap) -> Frame {
        Frame { pending: level(stream.into_iter().collect()).into_iter(), done: Vec::new(), wrap }
    }

    fn handed(self, finished: Vec<TokenTree>) -> Walked<Building<L>, TokenStream> {
        let Building { mut stack, level } = self;
        match stack.last_mut() {
            Some(parent) => {
                parent.done.joining(finished);
                Walked::Going(Building { stack, level })
            }
            None => Walked::Reached(finished.into_iter().collect()),
        }
    }
}

impl<L: Fn(Vec<TokenTree>) -> Vec<Rebuilt>> Frontier for Building<L> {
    type Reached = TokenStream;

    fn stepped(self) -> Walked<Building<L>, TokenStream> {
        let Building { mut stack, level } = self;
        let Some(mut top) = stack.pop() else { return Walked::Reached(TokenStream::new()) };
        match top.pending.next() {
            Some(Rebuilt::Leaf(tree)) => {
                top.done.joining(vec![tree]);
                stack.joining(vec![top]);
                Walked::Going(Building { stack, level })
            }
            Some(Rebuilt::Kept(stream)) => {
                top.done.joining(stream.into_iter().collect());
                stack.joining(vec![top]);
                Walked::Going(Building { stack, level })
            }
            Some(Rebuilt::Nested(delimiter, stream)) => {
                let opened = Building::opened(&level, stream, Wrap::Group(delimiter));
                stack.joining(vec![top, opened]);
                Walked::Going(Building { stack, level })
            }
            Some(Rebuilt::Spliced(stream)) => {
                let opened = Building::opened(&level, stream, Wrap::Splice);
                stack.joining(vec![top, opened]);
                Walked::Going(Building { stack, level })
            }
            None => match top.wrap {
                Wrap::Root => Walked::Reached(top.done.into_iter().collect()),
                Wrap::Group(delimiter) => {
                    let group = TokenTree::Group(Group::new(delimiter, top.done.into_iter().collect()));
                    Building { stack, level }.handed(vec![group])
                }
                Wrap::Splice => Building { stack, level }.handed(top.done),
            },
        }
    }
}
