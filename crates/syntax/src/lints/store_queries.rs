use std::collections::BTreeSet;
use std::sync::Arc;

use invariants::Ignoring;
use proc_macro2::TokenStream;
use syn::parse::{ParseStream, Parser};
use syn::{LitStr, Macro, Token, Type};

use crate::finding::Finding;
use crate::hooks::{Expanded, Hooks};
use crate::ignored::Ignored;
use crate::lint::{Fact, Lint, Reads};
use crate::source::Source;
use crate::workspace::Package;

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct QueryFacts(BTreeSet<String>);
}

#[derive(Debug, Default)]
pub(crate) struct StoreQueries {
    found: QueryFacts,
}

impl StoreQueries {
    const PORT: &'static str = "store_ports";
    const QUERY: &'static str = "query";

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
        &self.0
    }
}

impl Hooks for StoreQueries {
    fn macro_called(&mut self, invocation: &Macro) -> Expanded {
        let segments = &invocation.path.segments;
        let port = segments.first().filter(|first| first.ident == StoreQueries::PORT);
        let query = port.and(segments.last()).filter(|last| last.ident == StoreQueries::QUERY);
        let literal = query
            .and_then(|_query| StoreQueries::literal.parse2(invocation.tokens.clone()).ignoring(Ignored::Unparsed));
        self.found.0.extend(literal.map(|written| written.value()));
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

    fn fact(self, _: &'file Source) -> QueryFacts {
        self.found
    }
}

impl Fact for QueryFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        Vec::new()
    }
}
