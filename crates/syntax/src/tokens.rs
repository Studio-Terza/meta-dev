use std::iter;
use std::ops::ControlFlow;

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use syn::Type;

#[derive(Debug)]
pub(crate) struct Tokens;

#[derive(Debug)]
pub(crate) enum Rebuilt {
    Leaf(TokenTree),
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

impl Tokens {
    pub(crate) fn streams(root: TokenStream) -> Vec<TokenStream> {
        let walked = iter::repeat(()).try_fold((vec![root], Vec::new()), |(mut stack, mut seen), ()| {
            let Some(stream) = stack.pop() else { return ControlFlow::Break(seen) };
            stack.extend(stream.clone().into_iter().filter_map(|tree| match tree {
                TokenTree::Group(group) => Some(group.stream()),
                TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
            }));
            seen.push(stream);
            ControlFlow::Continue((stack, seen))
        });
        match walked {
            ControlFlow::Break(seen) | ControlFlow::Continue((_, seen)) => seen,
        }
    }

    pub(crate) fn rebuilt(root: TokenStream, level: impl Fn(Vec<TokenTree>) -> Vec<Rebuilt>) -> TokenStream {
        let opened = |stream: TokenStream, wrap: Wrap| Frame {
            pending: level(stream.into_iter().collect()).into_iter(),
            done: Vec::new(),
            wrap,
        };
        let first = vec![opened(root, Wrap::Root)];
        let built = iter::repeat(()).try_fold(first, |mut stack, ()| {
            let Some(mut top) = stack.pop() else { return ControlFlow::Break(TokenStream::new()) };
            match top.pending.next() {
                Some(Rebuilt::Leaf(tree)) => {
                    top.done.push(tree);
                    stack.push(top);
                    ControlFlow::Continue(stack)
                }
                Some(Rebuilt::Nested(delimiter, stream)) => {
                    stack.extend([top, opened(stream, Wrap::Group(delimiter))]);
                    ControlFlow::Continue(stack)
                }
                Some(Rebuilt::Spliced(stream)) => {
                    stack.extend([top, opened(stream, Wrap::Splice)]);
                    ControlFlow::Continue(stack)
                }
                None => match top.wrap {
                    Wrap::Root => ControlFlow::Break(top.done.into_iter().collect()),
                    Wrap::Group(delimiter) => {
                        let group = TokenTree::Group(Group::new(delimiter, top.done.into_iter().collect()));
                        Tokens::handed(stack, vec![group])
                    }
                    Wrap::Splice => Tokens::handed(stack, top.done),
                },
            }
        });
        match built {
            ControlFlow::Break(stream) => stream,
            ControlFlow::Continue(_stack) => TokenStream::new(),
        }
    }

    fn handed(mut stack: Vec<Frame>, finished: Vec<TokenTree>) -> ControlFlow<TokenStream, Vec<Frame>> {
        match stack.last_mut() {
            Some(parent) => {
                parent.done.extend(finished);
                ControlFlow::Continue(stack)
            }
            None => ControlFlow::Break(TokenStream::new()),
        }
    }

    pub(crate) fn bare(written: &Type) -> &Type {
        let peeled = iter::successors(Some(written), |layer| match layer {
            Type::Reference(reference) => Some(&*reference.elem),
            Type::Paren(paren) => Some(&*paren.elem),
            Type::Group(group) => Some(&*group.elem),
            _ => None,
        });
        peeled.last().unwrap_or(written)
    }
}
