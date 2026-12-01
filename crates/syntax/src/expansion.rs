use std::collections::BTreeSet;

use invariants::Ignoring;
use proc_macro2::{Group, Punct, TokenStream, TokenTree};
use syn::parse::discouraged::Speculative;
use syn::parse::{ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use syn::{Block, Expr, Macro, Stmt, Token};

use crate::hooks::Expanded;
use crate::ignored::Ignored;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Statements(Invoked),
    Substituted,
    Path,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Invoked {
    Defining,
    Calling,
}

#[derive(Debug)]
pub(crate) struct Expansion(Vec<Stmt>);

impl Phase {
    pub(crate) fn admitted(self, expanded: Expanded) -> Option<Expanded> {
        match (expanded, self) {
            (Expanded::Statements, Phase::Statements(_))
            | (Expanded::Surface, Phase::Statements(Invoked::Calling) | Phase::Substituted | Phase::Path)
            | (Expanded::Path, Phase::Path) => Some(expanded),
            _ => None,
        }
    }
}

impl Invoked {
    const RULES: &'static str = "macro_rules";

    pub(crate) fn of(invocation: &Macro) -> Invoked {
        if invocation.path.is_ident(Invoked::RULES) { Invoked::Defining } else { Invoked::Calling }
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
        Expansion(bodies.into_iter().flat_map(Expansion::statements).collect())
    }

    pub(crate) fn walk<Visitor: for<'ast> Visit<'ast>>(&self, visitor: &mut Visitor) {
        self.0.iter().for_each(|statement| visitor.visit_stmt(statement));
    }

    fn transcribers(rules: TokenStream) -> Vec<TokenStream> {
        let groups = rules.into_iter().filter_map(|tree| match tree {
            TokenTree::Group(group) => Some(group.stream()),
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
        });
        groups.skip(1).step_by(2).collect()
    }

    fn statements(tokens: TokenStream) -> Vec<Stmt> {
        Expansion::parsed.parse2(tokens).ignoring(Ignored::Unparsed).unwrap_or_default()
    }

    fn parsed(input: ParseStream) -> syn::Result<Vec<Stmt>> {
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
        let trees: Vec<TokenTree> = body.into_iter().collect();
        let dropped = Expansion::dropped(&trees);
        let kept = trees.iter().enumerate().filter(|(at, _)| !dropped.contains(at));
        kept.flat_map(|(at, tree)| Expansion::kept(tree, at.checked_sub(1).and_then(|before| trees.get(before))))
            .collect()
    }

    fn kept(tree: &TokenTree, before: Option<&TokenTree>) -> Vec<TokenTree> {
        let repeated = before.and_then(Expansion::dollar);
        match tree {
            TokenTree::Group(group) => repeated.map_or_else(
                || vec![TokenTree::Group(Group::new(group.delimiter(), Expansion::unvaried(group.stream())))],
                |_dollar| Expansion::unvaried(group.stream()).into_iter().collect(),
            ),
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => vec![tree.clone()],
        }
    }

    fn dropped(trees: &[TokenTree]) -> BTreeSet<usize> {
        let dollars = trees.iter().enumerate().filter_map(|(at, tree)| Expansion::dollar(tree).map(|_dollar| at));
        dollars
            .flat_map(|at| {
                let repeated = trees.get(at + 1).and_then(|next| match next {
                    TokenTree::Group(_) => Expansion::repeat_end(trees, at + 2),
                    TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
                });
                [at].into_iter().chain(repeated.map_or_default(|end| (at + 2..=end).collect::<Vec<usize>>()))
            })
            .collect()
    }

    fn repeat_end(trees: &[TokenTree], start: usize) -> Option<usize> {
        [start, start + 1].into_iter().find(|at| {
            trees.get(*at).is_some_and(|tree| match tree {
                TokenTree::Punct(mark) => Expansion::REPEATS.contains(&mark.as_char()),
                TokenTree::Group(_) | TokenTree::Ident(_) | TokenTree::Literal(_) => false,
            })
        })
    }

    fn dollar(tree: &TokenTree) -> Option<&Punct> {
        match tree {
            TokenTree::Punct(mark) => Some(mark).filter(|dollar| dollar.as_char() == Expansion::DOLLAR),
            TokenTree::Group(_) | TokenTree::Ident(_) | TokenTree::Literal(_) => None,
        }
    }
}
