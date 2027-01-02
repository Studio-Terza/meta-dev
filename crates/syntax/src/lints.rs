mod bare_outcomes;
mod caught_errors;
mod derived_tables;
mod expression_flow;
mod hidden_types;
mod manual_iteration;
mod no_dyn;
mod no_free_fns;
mod no_macros;
mod no_test_only_api;
mod private_fields;
mod process_starters;
mod public_api_tests;
mod test_paths;
mod type_shape;
mod vec_out_params;

use std::fmt;
use std::marker::PhantomData;

use pipeline::{Count, Measure};
use syn::spanned::Spanned;
use syn::visit::Visit;

use crate::file::{File, Place};
use crate::lint::Found;
use crate::metadata::Metadata;
use crate::unused::Unused;
use crate::uses::Uses;

#[derive(Debug)]
pub(crate) struct Told {
    headline: &'static str,
    found: Vec<Found>,
}

impl fmt::Display for Told {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let found: String = self.found.iter().map(ToString::to_string).collect();
        write!(formatter, "{}:\n{found}", self.headline)
    }
}

pub(crate) trait Lint {
    const HEADLINE: &'static str;
}

#[derive(Debug)]
pub(crate) struct Search<'run, Named> {
    file: &'run File<'run>,
    found: Vec<Found>,
    lint: PhantomData<Named>,
}

impl<Named> Search<'_, Named> {
    fn note<'node, Node: Spanned + 'node>(
        &mut self,
        nodes: impl IntoIterator<Item = &'node Node>,
        said: impl fmt::Display,
    ) {
        let found = nodes.into_iter().map(|node| self.file.found(node, &said)).collect();
        self.found.joining(found);
    }
}

impl Told {
    const COMMENTS: &'static str = "comments are not allowed in this repository; say it in the names of the code";
    const OPTOUTS: &'static str = "every lib and bin target opts out of test, doctest and bench";
    const EDGES: &'static str =
        "a feature depends only on ports and the shape; two features meet only in stored data, git or GitHub";
    const FEATURES: &'static str = "no feature is there for tests; test through the API every build has";
    const BUDGET: &'static str = "test budget: cut test lines or test through fewer, table-driven cases";
    const WHOLE: usize = 100;
    const PERCENT_OF_TESTS: usize = 18;

    fn new(headline: &'static str, mut found: Vec<Found>) -> Told {
        found.sort();
        found.dedup();
        Told { headline, found }
    }

    fn by<'run, Named: Lint>(files: &'run [File<'run>]) -> Told
    where
        Search<'run, Named>: for<'node> Visit<'node>,
    {
        let found = files.iter().flat_map(|file| {
            let mut search = Search { file, found: Vec::new(), lint: PhantomData::<Named> };
            file.walk(&mut search);
            search.found
        });
        Told::new(Named::HEADLINE, found.collect())
    }

    fn walked<'run>(files: &'run [File<'run>]) -> Vec<Told> {
        vec![
            Told::by::<no_free_fns::NoFreeFns>(files),
            Told::by::<no_macros::NoMacros>(files),
            Told::by::<vec_out_params::VecOutParams>(files),
            Told::by::<type_shape::TypeShape>(files),
            Told::by::<expression_flow::ExpressionFlow>(files),
            Told::by::<manual_iteration::ManualIteration>(files),
            Told::by::<process_starters::ProcessStarters>(files),
            Told::by::<bare_outcomes::BareOutcomes>(files),
            Told::by::<caught_errors::CaughtErrors>(files),
            Told::by::<no_dyn::NoDyn>(files),
            Told::by::<private_fields::PrivateFields>(files),
            Told::by::<derived_tables::DerivedTables>(files),
            Told::by::<hidden_types::HiddenTypes>(files),
            Told::by::<no_test_only_api::NoTestOnlyApi>(files),
            Told::by::<test_paths::TestPaths>(files),
            Told::by::<public_api_tests::PublicApiTests>(files),
        ]
    }

    pub(crate) fn all(metadata: &Metadata, files: &[File<'_>], uses: Option<&Uses>) -> Vec<Told> {
        let whole = [
            Told::new(Unused::HEADLINE, uses.map_or_default(|read| Unused::all(metadata, files, read))),
            Told::new(Told::COMMENTS, files.iter().flat_map(File::comments).collect()),
            Told::new(Told::OPTOUTS, metadata.untested()),
            Told::new(Told::EDGES, metadata.beside()),
            Told::new(Told::FEATURES, metadata.tested()),
            Told::new(Told::BUDGET, Told::crowded(metadata, files).into_iter().collect()),
        ];
        whole.into_iter().chain(Told::walked(files)).filter(|told| !told.found.is_empty()).collect()
    }

    fn crowded(metadata: &Metadata, files: &[File<'_>]) -> Option<Found> {
        let all = Count::total(files.iter().map(File::lines));
        let tests = Count::total(files.iter().filter(|file| file.place() == Place::Tests).map(File::lines));
        let crowded = Count::total([tests; Told::WHOLE]) > Count::total([all; Told::PERCENT_OF_TESTS]);
        let said = format_args!("{tests} of {all} lines are tests, at most {}% may be", Told::PERCENT_OF_TESTS);
        crowded.then(|| metadata.first(said)).flatten()
    }
}
