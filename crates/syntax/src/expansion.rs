use std::collections::BTreeSet;

use invariants::Ignoring;
use proc_macro2::{Punct, TokenStream, TokenTree};
use syn::parse::discouraged::Speculative;
use syn::parse::{ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use syn::{Block, Error, Expr, Macro, Stmt, Token};

use crate::hooks::Expanded;
use crate::ignored::Ignored;
use crate::model::Invoked;
use crate::tokens::{Rebuilt, Tokens};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Statements(Invoked),
    Substituted,
    Path,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Admission {
    Walked,
    Passed,
}

#[derive(Debug)]
pub(crate) struct Expansion(Vec<Stmt>);

impl Phase {
    pub(crate) fn admits(self, chosen: Option<Expanded>) -> Admission {
        match (chosen, self) {
            (Some(Expanded::Statements), Phase::Statements(_))
            | (Some(Expanded::Surface), Phase::Statements(Invoked::Calling) | Phase::Substituted | Phase::Path)
            | (Some(Expanded::Path), Phase::Path) => Admission::Walked,
            _ => Admission::Passed,
        }
    }
}

impl Expansion {
    const DOLLAR: char = '$';
    const REPEATS: [char; 3] = ['*', '+', '?'];

    pub(crate) fn of(invocation: &Macro, phase: Phase) -> Expansion {
        let transcribers = || Expansion::transcribers(invocation.tokens.clone());
        let bodies = match (phase, Invoked::of(invocation)) {
            (Phase::Statements(_), Invoked::Calling) => vec![invocation.tokens.clone()],
            (Phase::Statements(_), Invoked::Defining) => transcribers(),
            (Phase::Substituted, Invoked::Defining) => transcribers().into_iter().map(Expansion::unvaried).collect(),
            (Phase::Substituted, Invoked::Calling) | (Phase::Path, _) => Vec::new(),
        };
        let parsed = bodies.into_iter().filter_map(|body| Expansion::parsed.parse2(body).ignoring(Ignored::Unparsed));
        Expansion(parsed.flatten().collect())
    }

    pub(crate) fn walk<Visitor: for<'ast> Visit<'ast>>(&self, visitor: &mut Visitor) {
        let _walked: usize = self.0.iter().map(|statement| visitor.visit_stmt(statement)).count();
    }

    fn transcribers(rules: TokenStream) -> Vec<TokenStream> {
        let groups = rules.into_iter().filter_map(|tree| match tree {
            TokenTree::Group(group) => Some(group.stream()),
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
        });
        groups.skip(1).step_by(2).collect()
    }

    fn parsed(input: ParseStream) -> Result<Vec<Stmt>, Error> {
        let attempt = input.fork();
        Block::parse_within(&attempt).ignoring(Ignored::Unparsed).map_or_else(
            || {
                let arguments = Punctuated::<Expr, Token![,]>::parse_terminated(input)?;
                Ok(arguments.into_iter().map(|argument| Stmt::Expr(argument, None)).collect())
            },
            |statements| {
                input.advance_to(&attempt);
                Ok(statements)
            },
        )
    }

    fn unvaried(body: TokenStream) -> TokenStream {
        Tokens::rebuilt(body, |trees| {
            let dropped = Expansion::dropped(&trees);
            let kept = trees.iter().enumerate().filter(|(at, _)| !dropped.contains(at));
            kept.map(|(at, tree)| Expansion::kept(tree, at.checked_sub(1).and_then(|before| trees.get(before))))
                .collect()
        })
    }

    fn kept(tree: &TokenTree, before: Option<&TokenTree>) -> Rebuilt {
        let repeated = before.and_then(Expansion::dollar);
        match tree {
            TokenTree::Group(group) => repeated.map_or_else(
                || Rebuilt::Nested(group.delimiter(), group.stream()),
                |_dollar| Rebuilt::Spliced(group.stream()),
            ),
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => Rebuilt::Leaf(tree.clone()),
        }
    }

    fn dropped(trees: &[TokenTree]) -> BTreeSet<usize> {
        let dollars = trees.iter().enumerate().filter_map(|(at, tree)| Expansion::dollar(tree).map(|_dollar| at));
        dollars
            .flat_map(|at| {
                let repeated = match trees.get(at + 1) {
                    Some(TokenTree::Group(_)) => Expansion::repetition(trees, at + 2),
                    Some(TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_)) | None => Vec::new(),
                };
                [at].into_iter().chain(repeated)
            })
            .collect()
    }

    fn repetition(trees: &[TokenTree], start: usize) -> Vec<usize> {
        let mut near = [start, start + 1].into_iter();
        let end = near.find(|at| {
            trees.get(*at).is_some_and(|tree| match tree {
                TokenTree::Punct(mark) => Expansion::REPEATS.contains(&mark.as_char()),
                TokenTree::Group(_) | TokenTree::Ident(_) | TokenTree::Literal(_) => false,
            })
        });
        end.map_or_default(|last| (start..=last).collect())
    }

    fn dollar(tree: &TokenTree) -> Option<&Punct> {
        match tree {
            TokenTree::Punct(mark) => Some(mark).filter(|dollar| dollar.as_char() == Expansion::DOLLAR),
            TokenTree::Group(_) | TokenTree::Ident(_) | TokenTree::Literal(_) => None,
        }
    }
}
