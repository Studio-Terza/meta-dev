use std::io::Write;
use std::process::{Command, ExitCode, Stdio};
use std::time::SystemTime;

use console_ports::Shown;
use file_ports::{Bytes, Location, Text};
use golden_recorder::{Record, Records};
use machine::{Answered, Asked, Driven, File, Played, Refusal, Tape};
use test_failure::{Failed, Passed};
use timer_ports::Wall;

#[test]
fn a_recorded_golden_is_written_where_its_record_says() -> Result<ExitCode, Failed> {
    let record = Record::new(&Location::from("goldens/g.txt"), &Shown::said("shown\n"));
    let marked = record.marked()?;
    let output = Shown::said(format_args!("running 1 test\nError: {}\nnoise\n", marked.read()));
    Passed::equal(&Records::heard(&output)?, &Records::from(vec![record]))
}

#[test]
fn the_recorder_asks_one_write_per_record_and_counts_the_writes_answered() -> Result<ExitCode, Failed> {
    let records = Records::from(vec![
        Record::new(&Location::from("goldens/a.txt"), &Shown::said("first\n")),
        Record::new(&Location::from("goldens/b.txt"), &Shown::said("second\n")),
    ]);
    let filed = Answered::Filed(Ok(Bytes::default()));
    let answers = [Answered::All(vec![filed.clone(), filed])];
    let Played { asked, ended } = records.asked().driven(Tape::new(Wall::from(SystemTime::UNIX_EPOCH), &answers[..]));
    let wrote = |path: &str, text: &str| Asked::Wrote(File::new(Location::from(path)), Text::new(text.to_owned()));
    Passed::equal(
        &(asked, ended.map(|counted| counted.map(|count| count.to_string()))),
        &(
            vec![Asked::All(vec![wrote("goldens/a.txt", "first\n"), wrote("goldens/b.txt", "second\n")])],
            Some(Ok("2".to_owned())),
        ),
    )
}

#[test]
fn a_refused_write_fails_the_recording_with_its_reason() -> Result<ExitCode, Failed> {
    let records = Records::from(vec![Record::new(&Location::from("goldens/a.txt"), &Shown::said("first\n"))]);
    let answers = [Answered::All(vec![Answered::Filed(Err(Refusal::Missing))])];
    let Played { ended, .. } = records.asked().driven(Tape::new(Wall::from(SystemTime::UNIX_EPOCH), &answers[..]));
    Passed::equal(&ended.map(|counted| counted.map(|count| count.to_string())), &Some(Err(Refusal::Missing)))
}

#[test]
fn the_recorder_says_how_many_goldens_it_heard() -> Result<ExitCode, Failed> {
    let mut child =
        Command::new(env!("CARGO_BIN_EXE_golden-recorder")).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    child.stdin.take().ok_or("the recorder takes input")?.write_all(b"running 1 test\nok\n")?;
    let output = child.wait_with_output()?;
    Passed::equal(
        &(output.status.success(), String::from_utf8(output.stdout)?),
        &(true, "recorded 0 goldens\n".to_owned()),
    )
}
