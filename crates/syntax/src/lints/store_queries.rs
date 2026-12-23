use std::collections::BTreeSet;
use std::mem;

use file_ports::Text;
use pipeline::Measure;

use crate::hooks::{Descent, Hooks};
use crate::known::Known;
use crate::lint::{Lint, Telling};
use crate::model::{Attribute, Struct, Token};
use crate::source::Source;

#[derive(newtype_derive::Measure, Debug, Default)]
pub(crate) struct QueryFacts {
    pub queries: BTreeSet<Text>,
}

#[derive(Debug, Default)]
pub(crate) struct StoreQueries {
    queries: BTreeSet<Text>,
}

impl QueryFacts {
    pub(crate) fn asked(&mut self) -> QueryFacts {
        QueryFacts { queries: mem::take(&mut self.queries) }
    }
}

impl Hooks for StoreQueries {
    fn structure(&mut self, item: Struct<'_>) -> Descent {
        let listed = item.attributes().named(Known::Statement).filter_map(Attribute::listed);
        let written = listed.filter_map(|tokens| {
            tokens.trees().into_iter().find_map(|tree| match tree {
                Token::Literal(literal) => literal.text(),
                Token::Word(_) | Token::Mark(_) | Token::Group => None,
            })
        });
        self.queries.joining(written.collect());
        Descent::Into
    }
}

impl<'file> Lint<'file> for StoreQueries {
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
