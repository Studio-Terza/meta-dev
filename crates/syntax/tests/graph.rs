use std::process::ExitCode;

use file_ports::Location;
use syntax::{Analysed, Asked, Reaching};
use test_failure::{Drawn, Failed, Passed, Trials};

const FIXTURE: &str = "tests/.fixtures/real_adapters";

#[derive(Debug)]
struct Split {
    fresh: Vec<Location>,
    cached: Vec<Location>,
}

impl Split {
    fn of(files: &[Location], drawn: &[bool]) -> Split {
        let asked: Vec<(Location, bool)> = files.iter().cloned().zip(drawn.iter().copied()).collect();
        let taken = |want: bool| {
            asked.iter().filter(|(_file, moved)| *moved == want).map(|(file, _moved)| file.clone()).collect()
        };
        Split { fresh: taken(true), cached: taken(false) }
    }
}

#[test]
fn a_file_s_edges_never_depend_on_which_files_the_run_asks_for_so_an_incremental_graph_equals_a_cold_one()
-> Result<ExitCode, Failed> {
    let root = Location::from(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let analysed = Analysed::loaded(&root, Reaching::Workspace)?;
    let cold = analysed.graphed(&Asked::Everything);
    let files = cold.files();
    let drawn = Drawn::<bool>::any().many(files.len()..=files.len());
    drawn.tried(Trials::Seeded, |dirty| {
        let Split { fresh, cached } = Split::of(&files, &dirty);
        let incremental = analysed.graphed(&Asked::Only(fresh)).joined(cold.kept(&cached));
        Passed::equal(&incremental, &cold)
    })
}

#[test]
fn a_cold_graph_reads_every_file_of_the_workspace_and_the_traits_each_one_implements() -> Result<ExitCode, Failed> {
    let root = Location::from(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let analysed = Analysed::loaded(&root, Reaching::Workspace)?;
    let cold = analysed.graphed(&Asked::Everything);
    let implemented = cold.implemented();
    Passed::all([Passed::equal(&cold.files().is_empty(), &false), Passed::equal(&implemented.is_empty(), &false)])
}
