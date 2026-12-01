#![deny(clippy::wildcard_enum_match_arm)]

use std::path::Path;
use std::process::ExitCode;
use tempfile::TempDir;
use test_failure::{Cases, Failed, Golden, Passed};

use file_ports::{Bytes, Disk, Files};
use grammar::lines::KeptLines;
use invariants::{Ignoring, ignored};
use port_core::{Calls, Run};
use proptest::prelude::{any, prop_assert_eq};
use proptest::test_runner::{Config, RngSeed, TestRunner};
use transcript_ports::transcripts_ops::{ReadFrom, Sessions};
use transcript_ports::{
    Authorship, Body, ClaudeCodeDir, Cursor, Instant, Kind, Line, ProjectSlug, Read, Record, SessionId, Skipped,
    Transcripts, Unrecognised,
};

ignored! {
    enum Ignored {
        Refused => "a text the check or parse refuses is the None the case expects",
    }
}

const DIRECTORY: &str = "work";
const SESSION: &str = "s1.jsonl";
const FIXTURE: &str = "tests/lines.jsonl";
const GOLDEN: &str = "tests/lines.txt";
const SLUGS: &str = "tests/slugs.toml";
const SLUGGED: &str = "tests/slugs.txt";

struct Transcript(String);

impl Transcript {
    fn fixture() -> Result<String, Failed> {
        Ok(Disk.read_text(&Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE))?.as_ref().to_owned())
    }

    fn read(&self, scratch: &Path, cursor: Cursor) -> Result<Read, Failed> {
        let directory = scratch.join(DIRECTORY);
        Disk.create_directories(&directory)?;
        Disk.write(&directory.join(SESSION), Bytes::from(&self.0))?;
        let run = Run::root();
        let port = run.port(ClaudeCodeDir::new(Disk, directory));
        let sessions = Transcripts::sessions(&port)?;
        let read = Transcripts::read_from(&port, sessions.first().ok_or("no session")?, cursor)?;
        drop(port);
        let measured = run.finish();
        let calls = [measured.snapshot().calls::<Sessions>(), measured.snapshot().calls::<ReadFrom>()];
        assert_eq!(
            (sessions.first().map(|session| session.stem().to_string()), calls),
            (Some("s1".to_owned()), [Calls::new(1); 2])
        );
        measured.settled()?;
        Ok(read)
    }

    fn shown(line: Line) -> Vec<String> {
        let edge = |skipped: &Skipped| skipped.parent().map(|above| format!("{} after {above}", skipped.uuid()));
        match line {
            Line::Said(record) => vec![Transcript::said(&record)],
            Line::Ended(task) => vec![format!("ended {task}")],
            Line::Skipped(skipped) => edge(&skipped).into_iter().collect(),
            Line::Unrecognised(unrecognised) => {
                let unknown: &Unrecognised = &unrecognised;
                let passing = unknown.passing().as_ref().and_then(edge);
                [format!("unrecognised {}", unknown.kind())].into_iter().chain(passing).collect()
            }
        }
    }

    fn said(record: &Record) -> String {
        let parent = record.parent().map(ToString::to_string);
        format!(
            "{:?} {} [{} in {} after {parent:?} at {}]",
            record.author(),
            record.text(),
            record.uuid(),
            record.session(),
            record.stamp()
        )
    }

    fn uuids(read: impl IntoIterator<Item = Line>) -> Vec<String> {
        read.into_iter()
            .filter_map(|line| match line {
                Line::Said(record) => Some(record.uuid().to_string()),
                Line::Ended(_) | Line::Skipped(_) | Line::Unrecognised(_) => None,
            })
            .collect()
    }
}

#[derive(Debug, serde::Deserialize)]
struct Slugs {
    workspaces: Vec<String>,
}

#[test]
fn a_workspace_slugs_to_the_harness_project_directory_it_names() -> Result<ExitCode, Failed> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let slugs: Slugs = Cases::read(&manifest.join(SLUGS))?;
    let shown: Vec<String> = slugs
        .workspaces
        .iter()
        .map(|workspace| {
            let slug = ProjectSlug::of(workspace);
            let named: &Path = slug.as_ref();
            format!("{workspace:?}: {}\n", named.display())
        })
        .collect();
    Golden::at(manifest, SLUGGED).checked(&shown.concat())
}

#[test]
fn every_fixture_line_reads_as_its_golden_classification() -> Result<ExitCode, Failed> {
    let scratch = TempDir::new()?;
    let read = Transcript(Transcript::fixture()?).read(scratch.path(), Cursor::default())?;
    let shown: String =
        read.into_iter().flat_map(Transcript::shown).flat_map(|class| [class, "\n".to_owned()]).collect();
    Golden::at(Path::new(env!("CARGO_MANIFEST_DIR")), GOLDEN).checked(&shown)
}

#[test]
fn resuming_from_the_cursor_yields_every_record_exactly_once() -> Result<ExitCode, Failed> {
    let lines: Vec<String> = KeptLines::from(Transcript::fixture()?.as_str()).into_iter().take(4).collect();
    let text = lines.concat();
    let scratch = TempDir::new()?;
    Passed::all((0..=text.len()).map(|cut| {
        let first = Transcript(text.chars().take(cut).collect()).read(scratch.path(), Cursor::default())?;
        let second = Transcript(text.clone()).read(scratch.path(), first.cursor())?;
        let together: Vec<String> = Transcript::uuids(first).into_iter().chain(Transcript::uuids(second)).collect();
        Passed::equal(&(cut, together.as_slice()), &(cut, ["1", "2"].map(str::to_owned).as_slice()))
    }))
}

#[test]
fn unknown_kinds_and_blocks_are_unrecognised_and_values_rebuild_from_their_display() -> Result<ExitCode, Failed> {
    let scratch = TempDir::new()?;
    let cases = ("[a-z]{1,8}-unheard", "[a-z]{1,8}_unheard", any::<Instant>(), any::<Kind>(), any::<SessionId>());
    let config = Config { failure_persistence: None, rng_seed: RngSeed::Fixed(0), ..Config::default() };
    let ran = TestRunner::new(config).run(&cases, |(kind, block, instant, named, session)| {
        let head = "\"uuid\":\"8\",\"parentUuid\":\"1\",\"sessionId\":\"s1\",\"timestamp\":\"2026-01-01T00:00:08Z\"";
        let unknown = format!("{{\"type\":\"{kind}\",{head},\"message\":{{\"content\":\"hi\"}}}}\n");
        let blocked = format!("{{\"type\":\"assistant\",{head},\"message\":{{\"model\":\"claude\",\"content\":[{{\"type\":\"{block}\"}}]}}}}\n");
        let shown = |text: String| Transcript(text).read(scratch.path(), Cursor::default()).map(|read| read.into_iter().flat_map(Transcript::shown).collect::<Vec<String>>());
        prop_assert_eq!(shown(unknown), Ok(vec![format!("unrecognised {kind}"), "8 after 1".to_owned()]));
        prop_assert_eq!(shown(blocked), Ok(vec![format!("unrecognised {block}"), "8 after 1".to_owned()]));
        prop_assert_eq!(Instant::try_new(instant.to_string()).ignoring(Ignored::Refused), Some(instant));
        prop_assert_eq!(Kind::try_new(named.to_string()).ignoring(Ignored::Refused), Some(named));
        prop_assert_eq!(SessionId::try_new(session.to_string()).ignoring(Ignored::Refused), Some(session));
        Ok(())
    });
    Passed::succeeded(ran)
}

#[test]
fn values_are_built_only_from_the_texts_they_admit() {
    let built = |text: &str| {
        [
            Instant::try_new(text.to_owned()).ignoring(Ignored::Refused).map(|made| made.to_string()),
            Kind::try_new(text.to_owned()).ignoring(Ignored::Refused).map(|made| made.to_string()),
            SessionId::try_new(text.to_owned()).ignoring(Ignored::Refused).map(|made| made.to_string()),
            Body::try_new(text.to_owned()).ignoring(Ignored::Refused).map(|made| made.to_string()),
            text.parse::<Authorship>().ignoring(Ignored::Refused).map(|made| made.to_string()),
        ]
    };
    let all = |text: &str, admitted: [u8; 5]| admitted.map(|admits| (admits == 1).then(|| text.to_owned()));
    assert_eq!(built(""), all("", [0, 0, 0, 1, 0]));
    assert_eq!(built("s1"), all("s1", [1, 1, 1, 1, 0]));
    assert_eq!(built("said\0plainly"), all("said\0plainly", [1, 1, 1, 0, 0]));
    assert_eq!([built("owner"), built("lead")], [all("owner", [1; 5]), all("lead", [1; 5])]);
}
