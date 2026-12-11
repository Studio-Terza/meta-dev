#![deny(clippy::wildcard_enum_match_arm)]

use std::ffi::OsStr;
use std::process::ExitCode;
use test_failure::{Drawn, Failed, Passed};

use grammar::lines::KeptLines;
use invariants::{Ignoring, ignored};
use json_ports::Json;
use newtype::Wrapping;
use transcript_ports::{
    AgentId, Authorship, Body, Cursor, Instant, Kind, Line, ProjectSlug, Read, Record, SessionId, Skipped, Unrecognised,
};

ignored! {
    enum Ignored {
        Refused => "a text the check or parse refuses is the None the case expects",
    }
}

const FIXTURE: &str = include_str!("lines.jsonl");
const STEPS: &str = include_str!("steps.jsonl");

struct Transcript;

impl Transcript {
    fn shown(line: Line) -> Vec<String> {
        let edge = |skipped: &Skipped| skipped.made(|uuid, parent| parent.map(|above| format!("{uuid} after {above}")));
        match line {
            Line::Said(record) => vec![Transcript::said(&record)],
            Line::Fed(fed) => fed.made(|placed, at, text| {
                let shown = edge(placed).map_or_else(String::new, |after| format!(" [{after}]"));
                vec![format!("fed at {at}{shown}: {text}")]
            }),
            Line::Ended(task) => vec![format!("ended {task}")],
            Line::Skipped(skipped) => edge(&skipped).into_iter().collect(),
            Line::Unrecognised(unrecognised) => {
                let unknown: &Unrecognised = &unrecognised;
                let passing = unknown.passing().as_ref().and_then(edge);
                unknown.made(|kind| [format!("unrecognised {kind}")].into_iter().chain(passing).collect())
            }
        }
    }

    fn said(record: &Record) -> String {
        record.made(|uuid, parent, session, at, author, text| {
            let above = parent.map(ToString::to_string);
            format!("{author:?} {text} [{uuid} in {session} after {above:?} at {at}]")
        })
    }

    fn uuids(read: impl IntoIterator<Item = Line>) -> Vec<String> {
        read.into_iter()
            .filter_map(|line| match line {
                Line::Said(record) => {
                    Some(record.made(|uuid, _parent, _session, _at, _author, _text| uuid.to_string()))
                }
                Line::Fed(_) | Line::Ended(_) | Line::Skipped(_) | Line::Unrecognised(_) => None,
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
    let slugs: Slugs = test_failure::cases!("tests/slugs.toml")?;
    let shown: Vec<String> = slugs
        .workspaces
        .iter()
        .map(|workspace| {
            let slug = ProjectSlug::of(workspace);
            let named: &OsStr = slug.as_ref();
            format!("{workspace:?}: {}\n", named.display())
        })
        .collect();
    test_failure::golden!("tests/slugs.txt").checked(shown.concat())
}

#[test]
fn every_fixture_line_reads_as_its_golden_classification() -> Result<ExitCode, Failed> {
    let read = Read::complete(FIXTURE.as_bytes(), Cursor::default())?;
    let shown: String =
        read.into_iter().flat_map(Transcript::shown).flat_map(|class| [class, "\n".to_owned()]).collect();
    test_failure::golden!("tests/lines.txt").checked(shown)
}

#[test]
fn every_turn_opening_and_counted_call_reads_as_its_golden_step() -> Result<ExitCode, Failed> {
    let read = Read::complete(STEPS.as_bytes(), Cursor::default())?;
    let shown = read.steps().iter().map(|step| Ok(format!("{}\n", Json::Compact.written(step)?)));
    test_failure::golden!("tests/steps.txt").checked(shown.collect::<Result<String, Failed>>()?)
}

#[test]
fn resuming_from_the_cursor_yields_every_record_exactly_once() -> Result<ExitCode, Failed> {
    let lines: Vec<String> = KeptLines::from(FIXTURE).into_iter().take(4).collect();
    let text = lines.concat();
    Passed::all((0..=text.len()).map(|cut| {
        let first = Read::complete(text.as_bytes().get(..cut).unwrap_or_default(), Cursor::default())?;
        let resumed = first.reached(|cursor| usize::try_from(cursor.inner().position()))?;
        let second =
            first.reached(|cursor| Read::complete(text.as_bytes().get(resumed..).unwrap_or_default(), cursor))?;
        let together: Vec<String> = Transcript::uuids(first).into_iter().chain(Transcript::uuids(second)).collect();
        Passed::equal(&(cut, together.as_slice()), &(cut, ["1", "2"].map(str::to_owned).as_slice()))
    }))
}

#[test]
fn unknown_kinds_and_blocks_are_unrecognised_and_values_rebuild_from_their_display() -> Result<ExitCode, Failed> {
    let cases = Drawn::of((
        Drawn::of("[a-z]{1,8}-unheard"),
        Drawn::of("[a-z]{1,8}_unheard"),
        Drawn::<Instant>::any(),
        Drawn::<Kind>::any(),
        Drawn::<SessionId>::any(),
    ));
    Passed::always(&cases, |(kind, block, instant, named, session)| {
        let head = "\"uuid\":\"8\",\"parentUuid\":\"1\",\"sessionId\":\"s1\",\"timestamp\":\"2026-01-01T00:00:08Z\"";
        let unknown = format!("{{\"type\":\"{kind}\",{head},\"message\":{{\"content\":\"hi\"}}}}\n");
        let blocked = format!(
            "{{\"type\":\"assistant\",{head},\"message\":{{\"model\":\"claude\",\"content\":[{{\"type\":\"{block}\"}}]}}}}\n"
        );
        let shown = |text: String| {
            Read::complete(text.as_bytes(), Cursor::default())
                .map_err(Failed::from)
                .map(|read| read.into_iter().flat_map(Transcript::shown).collect::<Vec<String>>())
        };
        Passed::all([
            Passed::equal(&shown(unknown), &Ok(vec![format!("unrecognised {kind}"), "8 after 1".to_owned()])),
            Passed::equal(&shown(blocked), &Ok(vec![format!("unrecognised {block}"), "8 after 1".to_owned()])),
            Passed::equal(&Instant::try_new(instant.to_string()).ignoring(Ignored::Refused), &Some(instant)),
            Passed::equal(&Kind::try_new(named.to_string()).ignoring(Ignored::Refused), &Some(named)),
            Passed::equal(&SessionId::try_new(session.to_string()).ignoring(Ignored::Refused), &Some(session)),
        ])
    })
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
            AgentId::try_new(text.to_owned()).ignoring(Ignored::Refused).map(|made| made.to_string()),
        ]
    };
    let all = |text: &str, admitted: [u8; 6]| admitted.map(|admits| (admits == 1).then(|| text.to_owned()));
    assert_eq!(built(""), all("", [0, 0, 0, 1, 0, 0]));
    assert_eq!(built("s1"), all("s1", [1, 1, 1, 1, 0, 1]));
    assert_eq!(built("said\0plainly"), all("said\0plainly", [1, 1, 1, 0, 0, 1]));
    assert_eq!([built("owner"), built("lead")], [all("owner", [1; 6]), all("lead", [1; 6])]);
}
