#![deny(clippy::wildcard_enum_match_arm)]

use std::ffi::OsStr;
use std::process::ExitCode;
use test_failure::{Drawn, Failed, Passed};

use file_ports::Location;
use grammar::Grammar;
use grammar::lines::KeptLines;
use invariants::{Ignoring, ignored};
use json_ports::Json;
use newtype::{Guarded, Wrapping};
use transcript_ports::{
    AgentId, Authorship, Body, Call, Cursor, Instant, Kind, Line, Offset, ProjectSlug, Read, Record, SessionId,
    Skipped, Spend, Step, TaskFile, TaskId, Turn, Unrecognised, Uuid,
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
        let edge = |skipped: &Skipped| skipped.parent().map(|above| format!("{} after {above}", skipped.uuid()));
        match line {
            Line::Said(record) => vec![Transcript::said(&record)],
            Line::Fed(fed) => {
                let placed = edge(fed.placed()).map_or_else(String::new, |after| format!(" [{after}]"));
                vec![format!("fed at {}{placed}: {}", fed.at(), fed.text())]
            }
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

    fn called(call: &Call) -> String {
        let spent =
            [Spend::Fresh, Spend::Written, Spend::Read, Spend::Output].map(|spend| *call.usage().spent(spend).inner());
        let tools: Vec<String> = call
            .tools()
            .iter()
            .map(|tool| {
                format!("{} {} {:?}", tool.id().inner(), tool.name().inner(), tool.target().map(ToString::to_string))
            })
            .collect();
        format!("{} {spent:?} {tools:?} {:?}", call.message().inner(), call.place().map(|place| place.inner().clone()))
    }

    fn uuids(read: impl IntoIterator<Item = Line>) -> Vec<String> {
        read.into_iter()
            .filter_map(|line| match line {
                Line::Said(record) => Some(record.uuid().to_string()),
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
fn every_counted_call_says_its_usage_tools_and_place_under_its_own_names() -> Result<ExitCode, Failed> {
    let read = Read::complete(STEPS.as_bytes(), Cursor::default())?;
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
    let made = |count: i64| Offset::try_new(count).map(|offset| *offset.inner()).map_err(|why| why.to_string());
    Passed::all([
        Passed::equal(&made(7), &Ok(7)),
        Passed::equal(&made(0), &Ok(0)),
        Passed::equal(&made(-1), &Err(String::from("an offset into a file is never negative, not -1"))),
        Passed::equal(
            &Offset::try_new(7)
                .map(|offset| offset.advanced(5).map(|ahead| *ahead.inner()))
                .map_err(|why| why.to_string()),
            &Ok(Some(12)),
        ),
    ])
}

#[test]
fn a_task_id_reads_back_as_the_text_it_names() -> Result<ExitCode, Failed> {
    let named = |text: &str| TaskId::try_new(text.to_owned()).map(|task| task.to_string());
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
fn a_notice_names_the_first_task_id_it_tags() -> Result<ExitCode, Failed> {
    let task = |notice: &str| TaskId::read(notice).map(|read| read.to_string());
    let notice = "<task-notification>\n<task-id>bhyzfnpyp</task-id>\n<status>killed</status>\n</task-notification>";
    Passed::all([
        Passed::equal(&task(notice), &Some(String::from("bhyzfnpyp"))),
        Passed::equal(&task("<task-id>first</task-id><task-id>second</task-id>"), &Some(String::from("first"))),
        Passed::equal(&["<task-id></task-id>", "<task-id>open", "no notice here", ""].map(task), &[const { None }; 4]),
    ])
}

#[test]
fn a_task_file_s_stem_names_the_ids_its_task_may_be_stopped_by() -> Result<ExitCode, Failed> {
    let ids = |stem: &str| {
        TaskFile::read(stem).map(|file| file.into_iter().map(|id| id.to_string()).collect::<Vec<String>>().join(" "))
    };
    let named = |shown: &str| Some(shown.to_owned());
    Passed::all([
        Passed::equal(&ids("bjjcy92fd"), &named("bjjcy92fd")),
        Passed::equal(&ids("a26ca09f4c3ef4cfd"), &named("a26ca09f4c3ef4cfd")),
        Passed::equal(&ids("agent-a26ca09f4c3ef4cfd"), &named("a26ca09f4c3ef4cfd")),
        Passed::equal(&ids("agent-anoskip-0bb9aacb9e503d6c"), &named("anoskip-0bb9aacb9e503d6c noskip")),
        Passed::equal(&ids("agent-ab0-sample-83f6552a698d193e"), &named("ab0-sample-83f6552a698d193e b0-sample")),
        Passed::equal(&ids("agent-abusy"), &named("agent-abusy")),
        Passed::equal(&["a/b", ""].map(ids), &[None, None]),
    ])
}

#[test]
fn a_reply_under_eight_words_answers_the_lead_s_last_question_or_else_its_last_sentence() -> Result<ExitCode, Failed> {
    let body = |text: &str| Body::try_new(text.to_owned());
    let answered = |lead: &str| -> Result<Option<String>, Failed> {
        Ok(body("yes\nmerge it")?.answered(Some(&body(lead)?)).map(|sentence| sentence.to_string()))
    };
    let said = |sentence: &str| Some(sentence.to_owned());
    let lead = body("Shall I merge it now?")?;
    Passed::all([
        Passed::equal(&answered("The sweep is green. Shall I merge it now?")?, &said("Shall I merge it now?")),
        Passed::equal(&answered("The sweep is green. I will hold.")?, &said("I will hold.")),
        Passed::equal(&answered("Shall I merge v1.2 now? It is green.")?, &said("Shall I merge v1.2 now?")),
        Passed::equal(&answered("Shall I merge it? Or hold? It is green.")?, &said("Or hold?")),
        Passed::equal(&answered("It is green\nI hold")?, &said("I hold")),
        Passed::equal(&answered("Merge it?\nOr hold  it?")?, &said("Or hold  it?")),
        Passed::equal(&answered("")?, &None),
        Passed::equal(&body("one two three four five six seven")?.answered(Some(&lead)), &Some(lead.clone())),
        Passed::equal(&body("one two three four five six seven eight")?.answered(Some(&lead)), &None),
        Passed::equal(&body("yes")?.answered(None), &None),
    ])
}

#[test]
fn a_uuid_is_one_bare_word() -> Result<ExitCode, Failed> {
    let bare = |text: &str| Uuid::try_new(text.to_owned()).is_ok();
    Passed::all([
        Passed::equal(&["abc", "_a-9"].map(bare), &[true; 2]),
        Passed::equal(&["msg:1", "a b", "-a", "", "abc\n"].map(bare), &[false; 5]),
    ])
}

#[test]
fn resuming_from_the_cursor_yields_every_record_exactly_once() -> Result<ExitCode, Failed> {
    let lines: Vec<String> = KeptLines::from(FIXTURE).into_iter().take(4).collect();
    let text = lines.concat();
    Passed::all((0..=text.len()).map(|cut| {
        let first = Read::complete(text.as_bytes().get(..cut).unwrap_or_default(), Cursor::default())?;
        let resumed = usize::try_from(first.cursor().inner().position())?;
        let second = Read::complete(text.as_bytes().get(resumed..).unwrap_or_default(), first.cursor())?;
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
