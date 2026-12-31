use invariants::Ignoring;
use pipeline::Measure;
use proc_macro2::{TokenStream, TokenTree};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use syn::{Block, Expr, File, Macro, Stmt, Token};

use crate::ignored::Ignored;

#[derive(Debug, Default)]
pub(crate) struct Braces(Vec<Stmt>);

impl Braces {
    pub(crate) fn within(syntax: &File) -> Braces {
        let mut braces = Braces::default();
        braces.visit_file(syntax);
        braces
    }

    pub(crate) fn walk(&self, lint: &mut impl for<'node> Visit<'node>) {
        let _walked = self.0.iter().map(|held| lint.visit_stmt(held)).count();
    }

    fn transcribers(rules: &TokenStream) -> Vec<TokenStream> {
        let groups = rules.clone().into_iter().filter_map(|tree| match tree {
            TokenTree::Group(group) => Some(group.stream()),
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => None,
        });
        groups.skip(1).step_by(2).collect()
    }

    fn read(body: TokenStream) -> Vec<Stmt> {
        let statements = Block::parse_within.parse2(body.clone()).ignoring(Ignored::Unparsed);
        let listed = || {
            let values = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(body).ignoring(Ignored::Unparsed)?;
            Some(values.into_iter().map(|value| Stmt::Expr(value, None)).collect())
        };
        statements.or_else(listed).unwrap_or_default()
    }
}

impl<'ast> Visit<'ast> for Braces {
    fn visit_macro(&mut self, invocation: &'ast Macro) {
        let tokens = &invocation.tokens;
        let bodies =
            if invocation.path.is_ident("macro_rules") { Braces::transcribers(tokens) } else { vec![tokens.clone()] };
        let held = Braces(bodies.into_iter().flat_map(Braces::read).collect());
        held.walk(self);
        self.0.joining(held.0);
    }
}
