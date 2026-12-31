use std::fmt;

use pipeline::{Count, Measure};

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

macro_rules! lints {
    ($($module:ident::$lint:ident),* $(,)?) => {
        $(mod $module;)*

        impl Told {
            fn walked(files: &[File<'_>]) -> Vec<Told> {
                vec![$(Told::new($module::$lint::HEADLINE, files.iter().flat_map($module::$lint::found).collect())),*]
            }
        }
    };
}

lints! {
    no_free_fns::NoFreeFns,
    vec_out_params::VecOutParams,
    type_shape::TypeShape,
    expression_flow::ExpressionFlow,
    manual_iteration::ManualIteration,
    process_starters::ProcessStarters,
    bare_outcomes::BareOutcomes,
    no_dyn::NoDyn,
    private_fields::PrivateFields,
    derived_tables::DerivedTables,
    hidden_types::HiddenTypes,
    no_test_only_api::NoTestOnlyApi,
    test_paths::TestPaths,
    public_api_tests::PublicApiTests,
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
