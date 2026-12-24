use invariants::Ignoring;
use proc_macro2::{TokenStream, TokenTree};
use syn::parse::discouraged::Speculative;
use syn::parse::{ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use syn::{Block, Expr, Macro, Stmt, Token};

use crate::hooks::Expanded;
use crate::ignored::Ignored;
use crate::model::Invoked;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Statements(Invoked),
    Path,
}

#[derive(Debug)]
pub(crate) struct Expansion(Vec<Stmt>);

impl Phase {
    pub(crate) fn admitted(self, expanded: Expanded) -> Option<Expanded> {
        match (expanded, self) {
            (Expanded::Statements, Phase::Statements(_))
            | (Expanded::Surface, Phase::Statements(Invoked::Calling) | Phase::Path)
            | (Expanded::Path, Phase::Path) => Some(expanded),
            _ => None,
        }
    }
}

impl Expansion {
    pub(crate) fn of(invocation: &Macro) -> Expansion {
        let bodies = match Invoked::of(invocation) {
            Invoked::Calling => vec![invocation.tokens.clone()],
            Invoked::Defining => Expansion::transcribers(invocation.tokens.clone()),
        };
        Expansion(bodies.into_iter().flat_map(Expansion::statements).collect())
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
}
