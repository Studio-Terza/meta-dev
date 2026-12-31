use invariants::Ignoring;
use proc_macro2::{TokenStream, TokenTree};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use syn::{Block, Expr, Macro, Stmt, Token};

use crate::ignored::Ignored;

#[derive(Debug)]
pub(crate) struct Braces(Vec<Stmt>);

impl Braces {
    pub(crate) fn walk<'ast>(invocation: &'ast Macro, lint: &mut impl for<'node> Visit<'node>) {
        let tokens = &invocation.tokens;
        let bodies = if invocation.path.is_ident("macro_rules") {
            Braces::transcribers(tokens)
        } else {
            vec![tokens.clone()]
        };
        let _walked = bodies.into_iter().flat_map(|body| Braces::read(body).0).map(|held| lint.visit_stmt(&held)).count();
    }

    fn transcribers(rules: &TokenStream) -> Vec<TokenStream> {
        let groups = rules.clone().into_iter().filter_map(|tree| match tree {
            TokenTree::Group(group) => Some(group.stream()),
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
        });
        groups.skip(1).step_by(2).collect()
    }

    fn read(body: TokenStream) -> Braces {
        let statements = Block::parse_within.parse2(body.clone()).ignoring(Ignored::Unparsed);
        let listed = || {
            let values = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(body).ignoring(Ignored::Unparsed)?;
            Some(values.into_iter().map(|value| Stmt::Expr(value, None)).collect())
        };
        Braces(statements.or_else(listed).unwrap_or_default())
    }
}
