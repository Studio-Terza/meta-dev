#![deny(clippy::wildcard_enum_match_arm)]

use std::ffi::OsStr;
use std::process::ExitCode;
use test_failure::{Drawn, Embedded, Failed, Passed};

use failure_derive::Embedded;
use file_ports::{Location, Text};
use grammar::lines::KeptLines;
use invariants::{Ignoring, ignored};
use json_ports::Json;
use transcript_ports::{
    AgentId, Authorship, Body, Call, Cursor, Instant, Kind, Line, Offset, ProjectSlug, Read, Record, SessionId,
    Skipped, Step, TaskId, Turn, Unrecognised,
};

ignored! {
    enum Ignored {
        Refused => "a text the check or parse refuses is the None the case expects",
    }
}

#[derive(Embedded)]
#[embedded("lines.jsonl", "steps.jsonl", "slugs.toml", "slugs.txt", "lines.txt", "steps.txt")]
struct Goldens;

impl Goldens {
    fn read(named: &str) -> Result<Text, Failed> {
        let at = Location::from(named);
        let held = Goldens::tree().held().find(|held| held.path == at);
        Ok(held.ok_or_else(|| Failed::from(format!("{named} is not embedded")))?.text)
    }
}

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

    fn called(call: &Call) -> String {
        let tools: Vec<String> = call
            .tools()
            .iter()
            .map(|tool| tool.made(|id, name, target| format!("{id} {name} {:?}", target.map(ToString::to_string))))
            .collect();
        call.made(|message, _session, _at, _model, usage, place| {
            let spent = usage.made(|fresh, written, read, output| {
                [fresh, written, read, output].map(|held| held.to_string()).join(", ")
            });
            format!("{message} [{spent}] {tools:?} {:?}", place.map(ToString::to_string))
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
    let slugs: Slugs = Goldens::tree().cases(&Location::from("slugs.toml"))?;
    let shown: Vec<String> = slugs
        .workspaces
        .iter()
        .map(|workspace| {
            let slug = ProjectSlug::of(workspace);
            let named: &OsStr = slug.as_ref();
            format!("{workspace:?}: {}\n", named.display())
        })
        .collect();
    Goldens::tree().golden(&Location::from("slugs.txt")).checked(shown.concat())
}

#[test]
fn every_fixture_line_reads_as_its_golden_classification() -> Result<ExitCode, Failed> {
    let fixture = Goldens::read("lines.jsonl")?;
    let read = Read::complete(fixture.read().as_bytes(), Cursor::default())?;
    let shown: String =
        read.into_iter().flat_map(Transcript::shown).flat_map(|class| [class, "\n".to_owned()]).collect();
    Goldens::tree().golden(&Location::from("lines.txt")).checked(shown)
}

#[test]
fn every_turn_opening_and_counted_call_reads_as_its_golden_step() -> Result<ExitCode, Failed> {
    let steps = Goldens::read("steps.jsonl")?;
    let read = Read::complete(steps.read().as_bytes(), Cursor::default())?;
    let shown = read.steps().iter().map(|step| Ok(format!("{}\n", Json::Compact.written(step)?)));
    Goldens::tree().golden(&Location::from("steps.txt")).checked(shown.collect::<Result<String, Failed>>()?)
}

#[test]
fn every_counted_call_says_its_usage_tools_and_place_under_its_own_names() -> Result<ExitCode, Failed> {
    let steps = Goldens::read("steps.jsonl")?;
    let read = Read::complete(steps.read().as_bytes(), Cursor::default())?;
    let called = |step: &Step| match step {
        Step::Called(call) => Some(Transcript::called(call)),
        Step::Opened(_) => None,
    };
    let calls: Vec<String> = read.steps().iter().filter_map(called).collect();
    Passed::all([
        Passed::equal(&read.lines().len(), &34),
        Passed::equal(
            &calls,
            &vec![
                String::from("msg_1 [3, 200, 1000, 40] [] Some(\"/work/wt-ledger\")"),
                String::from(
                    "msg_1 [3, 200, 1000, 90] [\"t1 Bash Some(\\\"cargo test --workspace\\\")\"] Some(\"/work/wt-ledger\")",
                ),
                String::from(
                    "msg_2 [1, 0, 0, 5] [\"t2 Read Some(\\\"/work/wt-ledger/src/lib.rs\\\")\", \"t3 Grep None\", \"t4 TaskList None\"] None",
                ),
                String::from("msg_5 [10, 0, 0, 7] [\"t5 Edit Some(\\\"/work/a.rs\\\")\"] Some(\"/work\")"),
                String::from("msg_26 [0, 1, 0, 7] [] Some(\"/work/wt-ledger\")"),
            ],
        ),
    ])
}

#[test]
fn a_tail_ends_its_turn_when_the_last_entry_that_is_not_a_prompt_snapshot_ended_it() -> Result<ExitCode, Failed> {
    let head = "\"uuid\":\"9\",\"parentUuid\":\"1\",\"sessionId\":\"s1\",\"timestamp\":\"2026-01-01T00:00:09Z\"";
    let ended = format!(
        "{{\"type\":\"assistant\",{head},\"message\":{{\"model\":\"claude\",\"content\":[],\"stop_reason\":\"end_turn\"}}}}\n"
    );
    let going = format!(
        "{{\"type\":\"assistant\",{head},\"message\":{{\"model\":\"claude\",\"content\":[],\"stop_reason\":\"tool_use\"}}}}\n"
    );
    let trailing = format!("{{\"type\":\"attachment\",{head},\"attachment\":{{\"type\":\"prompt_snapshot\"}}}}\n");
    let asked = format!("{{\"type\":\"user\",{head},\"message\":{{\"content\":\"and again\"}}}}\n");
    Passed::all([
        Passed::equal(&Turn::from(ended.as_str()), &Turn::Ended),
        Passed::equal(&Turn::from(format!("{ended}{trailing}{trailing}").as_str()), &Turn::Ended),
        Passed::equal(&Turn::from(going.as_str()), &Turn::Open),
        Passed::equal(&Turn::from(format!("{ended}{asked}").as_str()), &Turn::Open),
        Passed::equal(&Turn::from(trailing.as_str()), &Turn::Open),
        Passed::equal(&Turn::from(""), &Turn::Open),
    ])
}

#[test]
fn a_short_owner_reply_answers_the_lead_s_last_question_and_a_long_one_answers_nothing() -> Result<ExitCode, Failed> {
    let said = |words: usize| Body::try_new(["yes"; 16].get(..words).unwrap_or_default().join(" "));
    let lead = Body::try_new(String::from("The sweep is green. Shall I merge it now?"))?;
    let answered = |words: usize| {
        said(words).and_then(|reply| reply.answered(Some(&lead))).map(|asked| asked.map(|body| body.to_string()))
    };
    let unasked = Body::try_new(String::from("The sweep is green. I will hold."))?;
    let alone = Body::try_new(String::from("yes"))?;
    Passed::all([
        Passed::equal(&answered(1).map_err(|why| why.to_string()), &Ok(Some(String::from("Shall I merge it now?")))),
        Passed::equal(&answered(7).map_err(|why| why.to_string()), &Ok(Some(String::from("Shall I merge it now?")))),
        Passed::equal(&answered(8).map_err(|why| why.to_string()), &Ok(None)),
        Passed::equal(&answered(9).map_err(|why| why.to_string()), &Ok(None)),
        Passed::equal(
            &alone
                .answered(Some(&unasked))
                .map(|asked| asked.map(|body| body.to_string()))
                .map_err(|why| why.to_string()),
            &Ok(Some(String::from("I will hold."))),
        ),
        Passed::equal(
            &alone.answered(None).map(|asked| asked.map(|body| body.to_string())).map_err(|why| why.to_string()),
            &Ok(None),
        ),
    ])
}

#[test]
fn a_session_is_named_by_the_stem_of_the_transcript_file_it_was_read_from() -> Result<ExitCode, Failed> {
    let named = |path: &str| SessionId::transcript(&Location::from(path)).map(|session| session.to_string());
    Passed::all([
        Passed::equal(&named("/p/-h-work/a-session.jsonl"), &Some(String::from("a-session"))),
        Passed::equal(&named("/p/-h-work/a-session.txt"), &None),
        Passed::equal(&named("/p/-h-work/a-session"), &None),
        Passed::equal(&named("/p/-h-work/.jsonl"), &None),
    ])
}

#[test]
fn an_offset_into_a_file_is_never_negative_and_keeps_the_count_it_was_made_from() -> Result<ExitCode, Failed> {
    let made = |count: i64| Offset::try_new(count).map(|held| held.to_string()).map_err(|why| why.to_string());
    Passed::all([
        Passed::equal(&made(7), &Ok(String::from("7"))),
        Passed::equal(&made(0), &Ok(String::from("0"))),
        Passed::equal(&made(-1), &Err(String::from("an offset into a file is never negative, not -1"))),
        Passed::equal(
            &Offset::try_new(7)
                .map(|offset| offset.advanced(5).map(|held| held.to_string()))
                .map_err(|why| why.to_string()),
            &Ok(Some(String::from("12"))),
        ),
    ])
}

#[test]
fn a_task_id_reads_back_as_the_text_it_names() -> Result<ExitCode, Failed> {
    let named = |text: &str| TaskId::try_new(text.to_owned()).map(|task| AsRef::<str>::as_ref(&task).to_owned());
    Passed::all([
        Passed::equal(&named("t1").map_err(|why| why.to_string()), &Ok(String::from("t1"))),
        Passed::equal(
            &named("a task that ran long").map_err(|why| why.to_string()),
            &Ok(String::from("a task that ran long")),
        ),
        Passed::equal(&named("").is_err(), &true),
    ])
}

#[test]
fn resuming_from_the_cursor_yields_every_record_exactly_once() -> Result<ExitCode, Failed> {
    let fixture = Goldens::read("lines.jsonl")?;
    let lines: Vec<String> = KeptLines::from(fixture.read()).into_iter().take(4).collect();
    let text = lines.concat();
    Passed::all((0..=text.len()).map(|cut| {
        let first = Read::complete(text.as_bytes().get(..cut).unwrap_or_default(), Cursor::default())?;
        let resumed = first.reached(|cursor| usize::try_from(cursor.position()))?;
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
