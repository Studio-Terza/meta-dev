use std::process::ExitCode;

use console_ports::Shown;
use file_ports::{Files, Location, Memory};
use golden_recorder::{Record, Records};
use newtype::Wrapping;
use test_failure::{Failed, Passed};

#[test]
fn a_recorded_golden_is_written_where_its_record_says() -> Result<ExitCode, Failed> {
    let path = Location::from("goldens/g.txt");
    let marked = Record::new(&path, &Shown::said("shown\n")).marked()?;
    let output = Shown::said(format_args!("running 1 test\nError: {}\nnoise\n", marked.read()));
    let files = Memory::default();
    let written = Records::heard(&output)?.written(&files)?.into_inner();
    Passed::equal(&(written, files.read_text(&path)?.read().to_owned()), &(1, "shown\n".to_owned()))
}
