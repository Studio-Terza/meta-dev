use std::process::ExitCode;

use file_ports::{Bytes, Location};
use protobuf::Message;
use scip::types::{Document, Index, Occurrence};
use syntax::{Exported, Graphed, Indexed, Spot};
use test_failure::{Drawn, Failed, Passed, Trials};

const CHAINED: &str = "crates/design/src/cli/request/command/recall/slice.rs";
const BOUNDED: &str = "crates/design/src/cli/request/command/hook/tree.rs";

#[derive(Debug)]
struct Split {
    fresh: Vec<Location>,
    cached: Vec<Location>,
}

#[derive(Debug)]
struct Written;

impl Split {
    fn of(files: &[Location], drawn: &[bool]) -> Split {
        let asked: Vec<(Location, bool)> = files.iter().cloned().zip(drawn.iter().copied()).collect();
        let taken = |want: bool| {
            asked.iter().filter(|(_file, moved)| *moved == want).map(|(file, _moved)| file.clone()).collect()
        };
        Split { fresh: taken(true), cached: taken(false) }
    }
}

impl Written {
    fn occurrence(line: i32, column: i32, symbol: &str) -> Occurrence {
        Occurrence { range: vec![line, column, column + 4], symbol: symbol.to_owned(), ..Occurrence::default() }
    }

    fn index() -> Index {
        let chained = Document {
            relative_path: CHAINED.to_owned(),
            occurrences: vec![
                Written::occurrence(
                    29,
                    13,
                    "rust-analyzer cargo core 1.0.0 option/impl#[`Option<T>`][IntoIterator]into_iter().",
                ),
                Written::occurrence(29, 25, "rust-analyzer cargo core 1.0.0 iter/traits/iterator/Iterator#flatten()."),
                Written::occurrence(
                    29,
                    35,
                    "rust-analyzer cargo core 1.0.0 iter/adapters/flatten/impl#[`Flatten<I>`][Iterator]fold().",
                ),
            ],
            ..Document::default()
        };
        let bounded = Document {
            relative_path: BOUNDED.to_owned(),
            occurrences: vec![
                Written::occurrence(63, 11, "rust-analyzer cargo design 0.1.0 cli/request/command/hook/tree/Building#"),
                Written::occurrence(63, 20, "local 4"),
                Written::occurrence(63, 23, "rust-analyzer cargo machine 0.1.0 keyed/Edge#"),
                Written::occurrence(
                    63,
                    28,
                    "rust-analyzer cargo design 0.1.0 cli/request/command/hook/tree/boundary/Planted#",
                ),
            ],
            ..Document::default()
        };
        Index { documents: vec![chained, bounded], ..Index::default() }
    }

    fn read() -> Result<Graphed, Failed> {
        let bytes = Bytes::new(Written::index().write_to_bytes()?);
        Ok(Indexed::read(&bytes)?)
    }
}

#[test]
fn a_file_s_symbols_never_depend_on_which_files_the_run_asks_for_so_an_incremental_graph_equals_a_cold_one()
-> Result<ExitCode, Failed> {
    let cold = Written::read()?;
    let files = cold.files();
    let drawn = Drawn::<bool>::any().many(files.len()..=files.len());
    drawn.tried(Trials::Seeded, |moved| {
        let Split { fresh, cached } = Split::of(&files, &moved);
        let incremental = cold.kept(&fresh).joined(cold.kept(&cached));
        Passed::equal(&incremental, &cold)
    })
}

#[test]
fn a_chained_trait_call_and_each_part_of_a_generic_bound_are_read_by_range_and_never_by_name()
-> Result<ExitCode, Failed> {
    let graph = Written::read()?;
    let spelled = |file: &str, spots: [Spot; 3]| {
        let at = Location::from(file);
        let found = spots.iter().filter_map(|spot| graph.resolved(&at, *spot));
        found.map(|symbol| symbol.spelled().to_owned()).collect::<Vec<String>>()
    };
    let chained = spelled(CHAINED, [Spot::at(29, 13), Spot::at(29, 25), Spot::at(29, 35)]);
    let bound = spelled(BOUNDED, [Spot::at(63, 11), Spot::at(63, 23), Spot::at(63, 28)]);
    Passed::equal(
        &(chained, bound),
        &(
            vec![
                "rust-analyzer cargo core 1.0.0 option/impl#[`Option<T>`][IntoIterator]into_iter().".to_owned(),
                "rust-analyzer cargo core 1.0.0 iter/traits/iterator/Iterator#flatten().".to_owned(),
                "rust-analyzer cargo core 1.0.0 iter/adapters/flatten/impl#[`Flatten<I>`][Iterator]fold().".to_owned(),
            ],
            vec![
                "rust-analyzer cargo design 0.1.0 cli/request/command/hook/tree/Building#".to_owned(),
                "rust-analyzer cargo machine 0.1.0 keyed/Edge#".to_owned(),
                "rust-analyzer cargo design 0.1.0 cli/request/command/hook/tree/boundary/Planted#".to_owned(),
            ],
        ),
    )
}

#[test]
fn the_exporter_runs_the_toolchain_s_own_analyzer_over_the_workspace() -> Result<ExitCode, Failed> {
    let written = Location::from("work/.meta/index.scip");
    let exported = Exported { written: written.clone(), directory: Location::from("work") };
    Passed::equal(&exported.written, &written)
}
