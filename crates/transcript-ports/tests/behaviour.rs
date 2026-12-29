#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::process::ExitCode;
use test_failure::{Drawn, Failed, Passed};

use file_ports::Location;
use grammar::Grammar;
use grammar::lines::KeptLines;
use invariants::{Ignoring, ignored};
use machine::{Answered, Commit, Fetch, Request};
use newtype::{Guarded, Wrapping};
use store_ports::{Prepared, Query, Value};
use timer_ports::Wall;
use transcript_ports::{
    AgentId, Authorship, Body, Cursor, EndedTasks, Instant, Kind, ProjectSlug, Read, ReadTo, SessionCursors, SessionId,
    TaskFile, TaskId, Turn, Uuid,
};

ignored! {
    enum Ignored {
        Refused => "a text the check or parse refuses is the None the case expects",
    }
}

const FIXTURE: &str = include_str!("lines.jsonl");
const STEPS: &str = include_str!("steps.jsonl");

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

struct Shown;

struct Stored;

impl Stored {
    fn read<Asking: Query + Clone>(query: Asking, rows: Vec<Vec<Value>>) -> Result<Asking::Rows, Failed> {
        let at = Wall::read("2026-12-11T00:00:00Z").ok_or("the start is not a time")?;
        Ok(Fetch::new(query).heard(&[Answered::Rows(rows)], at)?)
    }
}

impl Shown {
    fn by_line(text: &str) -> Result<String, Failed> {
        let shown = KeptLines::from(text).into_iter().map(|line| {
            let read = Read::complete(line.as_bytes(), Cursor::default())?;
            Ok(format!("{read:?}\n"))
        });
        shown.collect()
    }
}

#[test]
fn every_fixture_line_reads_as_its_golden_classification() -> Result<ExitCode, Failed> {
    test_failure::golden!("tests/lines.txt").checked(Shown::by_line(FIXTURE)?)
}

#[test]
fn every_turn_opening_and_counted_call_reads_as_its_golden_step() -> Result<ExitCode, Failed> {
    test_failure::golden!("tests/steps.txt").checked(Shown::by_line(STEPS)?)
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
    let made = |count: i64| Cursor::try_new(count).map(|offset| *offset.inner()).map_err(|why| why.to_string());
    Passed::all([
        Passed::equal(&made(7), &Ok(7)),
        Passed::equal(&made(0), &Ok(0)),
        Passed::equal(&made(-1), &Err(String::from("an offset into a file is never negative, not -1"))),
        Passed::equal(
            &Cursor::try_new(7)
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
    let stops = |stem: &str, task: &str| -> Result<bool, Failed> {
        let tasks = BTreeSet::from([TaskId::try_new(task.to_owned())?]);
        Ok(TaskFile::read(stem).and_then(|file| file.stopped(&tasks)).is_some())
    };
    Passed::all([
        Passed::equal(&stops("bjjcy92fd", "bjjcy92fd")?, &true),
        Passed::equal(&stops("bjjcy92fd", "another")?, &false),
        Passed::equal(&stops("a26ca09f4c3ef4cfd", "a26ca09f4c3ef4cfd")?, &true),
        Passed::equal(&stops("agent-a26ca09f4c3ef4cfd", "a26ca09f4c3ef4cfd")?, &true),
        Passed::equal(&stops("agent-a26ca09f4c3ef4cfd", "agent-a26ca09f4c3ef4cfd")?, &false),
        Passed::equal(&stops("agent-anoskip-0bb9aacb9e503d6c", "anoskip-0bb9aacb9e503d6c")?, &true),
        Passed::equal(&stops("agent-anoskip-0bb9aacb9e503d6c", "noskip")?, &true),
        Passed::equal(&stops("agent-ab0-sample-83f6552a698d193e", "ab0-sample-83f6552a698d193e")?, &true),
        Passed::equal(&stops("agent-ab0-sample-83f6552a698d193e", "b0-sample")?, &true),
        Passed::equal(&stops("agent-abusy", "agent-abusy")?, &true),
        Passed::equal(&["a/b", ""].map(TaskFile::read), &[None, None]),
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
    let said = |read: &Read| -> Vec<String> {
        [Authorship::Owner, Authorship::Lead]
            .iter()
            .flat_map(|author| read.by(*author))
            .map(ToString::to_string)
            .collect()
    };
    let start = ReadTo::from(SessionId::try_new("s1".to_owned())?);
    Passed::all((0..=text.len()).map(|cut| {
        let first = start.complete(text.as_bytes().get(..cut).unwrap_or_default())?;
        let reached = first.reached(&start).unwrap_or_else(|| start.clone());
        let resumed = usize::try_from(reached.position())?;
        let second = reached.complete(text.as_bytes().get(resumed..).unwrap_or_default())?;
        let together: Vec<String> = said(&first).into_iter().chain(said(&second)).collect();
        Passed::equal(
            &(cut, together.as_slice()),
            &(cut, ["typed words", "first second"].map(str::to_owned).as_slice()),
        )
    }))
}

#[test]
fn the_cursors_the_store_holds_say_where_each_session_was_read_to() -> Result<ExitCode, Failed> {
    let session = |named: &str| SessionId::try_new(named.to_owned());
    let row = vec![Value::Text("s1".to_owned()), Value::Integer(494)];
    let read = Stored::read(SessionCursors, vec![row])?;
    let none = Stored::read(SessionCursors, Vec::new())?;
    Passed::all([
        Passed::equal(&ReadTo::from(session("s1")?).resumed(&read).position(), &494),
        Passed::equal(&ReadTo::from(session("s2")?).resumed(&read).position(), &0),
        Passed::equal(&ReadTo::from(session("s1")?).resumed(&none).position(), &0),
    ])
}

#[test]
fn the_tasks_the_store_holds_are_the_ones_that_ended() -> Result<ExitCode, Failed> {
    let task = |named: &str| vec![Value::Text(named.to_owned())];
    let ended = Stored::read(EndedTasks, vec![task("t1"), task("t2")])?;
    let named: Vec<String> = ended.iter().map(ToString::to_string).collect();
    Passed::all([
        Passed::equal(&named, &["t1", "t2"].map(str::to_owned).to_vec()),
        Passed::equal(&Stored::read(EndedTasks, Vec::new())?, &Vec::new()),
    ])
}

#[test]
fn a_read_is_filed_as_its_messages_its_steps_and_where_it_ended() -> Result<ExitCode, Failed> {
    let start = ReadTo::from(SessionId::try_new("s9".to_owned())?);
    let read = start.complete(STEPS.as_bytes())?;
    let shown = |rows: Vec<Prepared<()>>| -> String {
        rows.into_iter().map(|row| format!("{:?}", Commit::of(row))).collect::<Vec<String>>().join("\n")
    };
    let said = shown(read.said());
    let filed = shown(read.reached(&start).ok_or("the read moved the cursor on")?.filed(&read));
    Passed::all([
        Passed::equal(&(said.contains("INTO messages"), said.contains(r#"Text("sure")"#)), &(true, true)),
        Passed::equal(&said.contains("cursors"), &false),
        Passed::equal(&(filed.contains("INTO openings"), filed.contains("INTO tool_uses")), &(true, true)),
        Passed::equal(&filed.contains(&format!(r#"[Text("s9"), Integer({})]"#, STEPS.len())), &true),
    ])
}

#[test]
fn a_stop_is_what_the_lead_last_said_before_the_hook_fed_it_back() -> Result<ExitCode, Failed> {
    let head = |minute: u8| {
        format!(r#""uuid":"m{minute}","parentUuid":"m0","sessionId":"s1","timestamp":"2026-01-01T00:0{minute}:00Z""#)
    };
    let lead = |minute: u8, text: &str| {
        let content = format!(r#"[{{"type":"text","text":"{text}"}}]"#);
        let message = format!(r#"{{"model":"claude","content":{content}}}"#);
        format!("{{\"type\":\"assistant\",{},\"message\":{message}}}\n", head(minute))
    };
    let fed = |minute: u8, text: &str| {
        let message = format!(r#"{{"content":"Stop hook feedback:\n{text}"}}"#);
        format!("{{\"type\":\"user\",{},\"message\":{message}}}\n", head(minute))
    };
    let unsaid = fed(1, "before anything was said");
    let first = [lead(2, "first"), fed(3, "o1 said so"), fed(4, "blocked")].concat();
    let text = [unsaid, first, lead(5, "second"), fed(6, "o2 said so")].concat();
    let stops = Read::complete(text.as_bytes(), Cursor::default())?.stops();
    let blocked = stops.iter().cloned().filter_map(|stop| stop.fed_with("blocked")).count();
    let owner = Uuid::try_new("o1".to_owned())?;
    let naming: Vec<bool> = stops.iter().map(|stop| stop.naming(&owner).is_some()).collect();
    let times = ["2026-01-01T00:02:00Z", "2026-01-01T00:03:00Z", "2026-01-01T00:04:00Z"];
    let later = times.map(|time| -> Result<bool, Failed> {
        let at = Instant::try_new(time.to_owned())?;
        Ok(stops.first().and_then(|stop| stop.later_than(&at)).is_some())
    });
    Passed::all([
        Passed::equal(
            &stops.iter().map(ToString::to_string).collect::<Vec<String>>(),
            &["first", "first", "second"].map(str::to_owned).to_vec(),
        ),
        Passed::equal(&blocked, &1),
        Passed::equal(&naming, &vec![true, false, false]),
        Passed::equal(&later, &[Ok(true), Ok(false), Ok(false)]),
    ])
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
    Passed::always(&cases, |(kind, block, instant, known, session)| {
        let head = "\"uuid\":\"8\",\"parentUuid\":\"1\",\"sessionId\":\"s1\",\"timestamp\":\"2026-01-01T00:00:08Z\"";
        let unknown = format!("{{\"type\":\"{kind}\",{head},\"message\":{{\"content\":\"hi\"}}}}\n");
        let blocked = format!(
            "{{\"type\":\"assistant\",{head},\"message\":{{\"model\":\"claude\",\"content\":[{{\"type\":\"{block}\"}}]}}}}\n"
        );
        let shown = |text: String| -> Result<Vec<String>, Failed> {
            let read = Read::complete(text.as_bytes(), Cursor::default())?;
            Ok(read.unrecognised().map(|unread| format!("{unread} {unread:?}")).collect())
        };
        let named = |tag: &str| {
            let placed = "uuid: Some(Uuid(\"8\")), parent: Some(Uuid(\"1\"))";
            Ok(vec![format!("{tag} Unrecognised {{ kind: Kind({tag:?}), {placed} }}")])
        };
        Passed::all([
            Passed::equal(&shown(unknown), &named(&kind)),
            Passed::equal(&shown(blocked), &named(&block)),
            Passed::equal(&Instant::try_new(instant.to_string()).ignoring(Ignored::Refused), &Some(instant)),
            Passed::equal(&Kind::try_new(known.to_string()).ignoring(Ignored::Refused), &Some(known)),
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
