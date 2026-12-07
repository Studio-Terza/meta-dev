use std::collections::BTreeSet;
use std::mem;

use crate::hooks::{Descent, Hooks};
use crate::lint::{Lint, Reads};
use crate::model::{Attribute, Struct, Token};
use crate::source::Source;

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct QueryFacts {
        queries: BTreeSet<String>,
    }
}

#[derive(Debug, Default)]
pub(crate) struct StoreQueries {
    queries: BTreeSet<String>,
}

impl StoreQueries {
    const STATEMENT: &'static str = "statement";
}

impl QueryFacts {
    pub(crate) fn queries(&self) -> &BTreeSet<String> {
        &self.queries
    }

    pub(crate) fn asked(&mut self) -> QueryFacts {
        QueryFacts { queries: mem::take(&mut self.queries) }
    }
}

impl Hooks for StoreQueries {
    fn structure(&mut self, item: Struct<'_>) -> Descent {
        let listed = item.attributes().named(StoreQueries::STATEMENT).filter_map(Attribute::listed);
        let written = listed.filter_map(|tokens| {
            tokens.trees().into_iter().find_map(|tree| match tree {
                Token::Literal(literal) => literal.text(),
                Token::Word(_) | Token::Mark(_) | Token::Group(_) => None,
            })
        });
        self.queries.extend(written);
        Descent::Into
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
        QueryFacts { queries: self.queries }
    }
}
