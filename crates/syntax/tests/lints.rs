use std::collections::BTreeSet;
use std::process::ExitCode;

use dispatch_ports::SystemShell;
use file_ports::{Disk, Files, Kind, Location, Naming};
use port_core::Run;
use syntax::{Failure, Judged, Metadata, Uses};
use test_failure::Failed;

const FIXTURES: &str = "tests/.fixtures";

#[test]
fn every_fixture_is_told_what_its_lints_find() -> Result<ExitCode, Failed> {
    let run = Run::root();
    let shell = run.port(SystemShell);
    let judged = |fixture: &Location| -> Result<Judged, Failure> {
        let metadata = Metadata::told(shell.ask(Metadata::asked(fixture.clone())))?;
        let sources = metadata.sources(&Disk)?;
        let printed = Some(fixture.join("uses.json")).filter(|path| Disk.kind(path) == Kind::File);
        let uses = printed.map(|path| Uses::read(&Disk, &path)).transpose()?;
        Judged::of(&metadata, &sources, uses.as_ref())
    };
    let fixtures: BTreeSet<Location> = Disk.entries(&Location::from(FIXTURES))?.into_iter().collect();
    let shown = fixtures.iter().map(|fixture| {
        let name = fixture.name(Naming::Whole).unwrap_or_default();
        let said = match judged(fixture) {
            Ok(told) => told.to_string(),
            Err(failure) => format!("{failure}\n"),
        };
        format!("$ {}\n{said}", name.display())
    });
    test_failure::golden!("tests/lints.txt").checked(shown.collect::<String>())
}
