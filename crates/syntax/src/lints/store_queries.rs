use std::collections::BTreeSet;
use std::mem;

use pipeline::Measure;

use crate::hooks::{Descent, Hooks, Node, Nodes};
use crate::lint::{Lint, Telling};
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
    const READS: Nodes = Nodes::of(&[Node::Struct]);

    fn structure(&mut self, item: Struct<'_>) -> Descent {
        let listed = item.attributes().named(StoreQueries::STATEMENT).filter_map(Attribute::listed);
        let written = listed.filter_map(|tokens| {
            tokens.trees().into_iter().find_map(|tree| match tree {
                Token::Literal(literal) => literal.text(),
                Token::Word(_) | Token::Mark(_) | Token::Group(_) => None,
            })
        });
        self.queries.joining(written.collect());
        Descent::Into
    }
}

impl<'file> Lint<'file> for StoreQueries {
    const HEADLINE: &'static str = "every store query is cached as the schema describes it";

    fn new(_: &'file Source) -> StoreQueries {
        StoreQueries::default()
    }
}

impl<'file> Telling<'file> for StoreQueries {
    type Fact = QueryFacts;

    fn fact(self, _: &'file Source) -> QueryFacts {
        QueryFacts { queries: self.queries }
    }
}
