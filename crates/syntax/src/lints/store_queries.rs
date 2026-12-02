use std::collections::BTreeSet;
use std::mem;
use std::sync::Arc;

use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::model::{Macro, Spoken};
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
    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let path = invocation.path();
        let port = path.names().next().filter(|first| *first == StoreQueries::PORT);
        let query = port.and(path.names().next_back()).filter(|last| *last == StoreQueries::QUERY);
        let read = query.map(|_query| invocation.text(Spoken::Typed));
        let unread = read.as_ref().filter(|written| written.is_none()).map(|_unread| {
            Found::at(
                path.line(),
                "a store query that is not a string literal cannot be checked against the cache",
                StoreQueries::FIX,
            )
        });
        self.queries.extend(read.flatten());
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
