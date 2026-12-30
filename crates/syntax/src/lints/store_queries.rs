use std::collections::BTreeSet;

use file_ports::Location;
use pipeline::Measure;
use sqlite_ports::Described;
use store_ports::StoreFailure;

use crate::hooks::{Descent, Hooks, Node};
use crate::lint::{Lint, Telling};
use crate::model::{Attribute, Struct, Token};
use crate::source::Source;
use crate::tree::Holding;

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
    pub(crate) fn described(
        &self,
        holding: &Holding,
        schema: &Location,
    ) -> Option<Result<Vec<Described>, StoreFailure>> {
        holding.described(schema, &self.queries)
    }
}

impl Hooks for StoreQueries {
    const READS: &'static [Node] = &[Node::Struct];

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
