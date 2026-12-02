use std::collections::BTreeSet;
use std::mem;
use std::sync::Arc;

use proc_macro2::TokenStream;
use syn::parse::{ParseStream, Parser};
use syn::spanned::Spanned;
use syn::{LitStr, Macro, Token, Type};

use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::source::Source;
use crate::workspace::Package;

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct QueryFacts {
        queries: BTreeSet<String>,
        unread: Findings,
    }
}

#[derive(Debug, Default)]
pub(crate) struct StoreQueries {
    queries: BTreeSet<String>,
    unread: Vec<Found>,
}

impl StoreQueries {
    const PORT: &'static str = "store_ports";
    const QUERY: &'static str = "query";
    const FIX: &'static str = "write the query as a string literal, so the cache check can read it";

    fn literal(input: ParseStream<'_>) -> syn::Result<LitStr> {
        let typed = (!input.peek(LitStr)).then(|| input.parse::<Type>().and_then(|_typed| input.parse::<Token![,]>()));
        typed.transpose()?;
        let literal = input.parse::<LitStr>()?;
        input.parse::<TokenStream>()?;
        Ok(literal)
    }
}

impl QueryFacts {
    pub(crate) fn queries(&self) -> &BTreeSet<String> {
        &self.queries
    }

    pub(crate) fn asked(&mut self) -> QueryFacts {
        QueryFacts { queries: mem::take(&mut self.queries), unread: Findings::default() }
    }
}

#[derive::hooked]
impl Hooks for StoreQueries {
    fn macro_called(&mut self, invocation: &Macro) -> Expanded {
        let segments = &invocation.path.segments;
        let port = segments.first().filter(|first| first.ident == StoreQueries::PORT);
        let query = port.and(segments.last()).filter(|last| last.ident == StoreQueries::QUERY);
        let read = query.map(|_query| StoreQueries::literal.parse2(invocation.tokens.clone()));
        let (written, unread) = match read {
            Some(Ok(written)) => (Some(written.value()), None),
            Some(Err(_unread)) => (
                None,
                Some(Found::spanned(
                    invocation.path.span(),
                    "a store query that is not a string literal cannot be checked against the cache",
                    StoreQueries::FIX,
                )),
            ),
            None => (None, None),
        };
        self.queries.extend(written);
        self.unread.extend(unread);
        Expanded::Path
    }
}

impl<'file> Lint<'file> for StoreQueries {
    const HEADLINE: &'static str = "every store query is cached as the schema describes it";
    const READS: Reads = Reads::All;

    type Fact = QueryFacts;

    fn new(_: &'file Source) -> StoreQueries {
        StoreQueries::default()
    }

    fn fact(self, source: &'file Source) -> QueryFacts {
        QueryFacts {
            queries: self.queries,
            unread: Findings::found(StoreQueries::HEADLINE, source.shown(), self.unread),
        }
    }
}

impl Fact for QueryFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        self.unread.into_iter().collect()
    }
}
