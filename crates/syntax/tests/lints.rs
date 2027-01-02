use std::collections::BTreeSet;
use std::process::ExitCode;

use dispatch_ports::{Ran, SystemShell};
use file_ports::{Disk, Files, Location, Naming};
use syntax::{Failure, Judged, Metadata, Uses};
use test_failure::{Cases, Failed};

const FIXTURES: &str = "tests/.fixtures";

#[test]
fn every_fixture_is_told_what_its_lints_find() -> Result<ExitCode, Failed> {
    let judged = |fixture: &Location, asked: Ran| -> Result<Judged, Failure> {
        let metadata = Metadata::told(asked)?;
        let files = metadata.files(&Disk)?;
        let printed = Disk.entries(fixture)?.into_iter().find(|path| *path == fixture.join("uses.json"));
        let uses = printed.map(|path| Uses::read(&Disk, &path)).transpose()?;
        Ok(Judged::of(&metadata, &files, uses.as_ref()))
    };
    let fixtures: BTreeSet<Location> = Disk.entries(&Location::from(FIXTURES))?.into_iter().collect();
    let shown = fixtures.iter().map(|fixture| {
        let name = fixture.name(Naming::Whole).unwrap_or_default();
        let asked = SystemShell::ran(&Metadata::asked(fixture.clone()))?;
        Ok(format!("$ {}\n{}", name.display(), Cases::ended(judged(fixture, asked))?))
    });
    test_failure::Golden::read("tests/lints.txt")?.checked(shown.collect::<Result<String, Failed>>()?)
}
