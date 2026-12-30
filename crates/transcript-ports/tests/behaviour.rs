#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::BTreeSet;
use std::process::ExitCode;
use test_failure::{Drawn, Failed, Passed};

use file_ports::{Bytes, Location, Naming, Size};
use grammar::Spelt;
use grammar::shell::{Act, Directory, Reach};
use json_ports::{Format, Json, Text};
use machine::{Answered, Commit, Fetch, ReadFrom, Recordings, Request};
use newtype::Newtype;
use store_ports::{Column, Prepared, Query, Value, Values, Written};
use timer_ports::Wall;
use transcript_ports::{
    AgentId, Authorship, Body, EndedTasks, Instant, Kind, ProjectSlug, Read, ReadTo, SessionCursors, SessionId,
    TaskFile, TaskId, ToolName, Turn, Uuid, WorkingDirectory,
};

const FIXTURE: &str = include_str!("lines.jsonl");
const STEPS: &str = include_str!("steps.jsonl");

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Slugs {
    workspaces: Vec<Location>,
}

#[test]
fn a_workspace_slugs_to_the_harness_project_directory_it_names() -> Result<ExitCode, Failed> {
    let slugs: Slugs = test_failure::cases!("tests/slugs.toml")?;
    let named = slugs.workspaces.iter();
    let slugged = |workspace: &Location| {
        let slug = workspace.called::<ProjectSlug>(Naming::Path)?;
        Some(format!("{:?}: {slug}\n", workspace.display().to_string()))
    };
    let shown: Vec<String> = named.filter_map(slugged).collect();
    test_failure::golden!("tests/slugs.txt").checked(shown.concat())
}

struct Shown;

struct Stored;

impl Stored {
    fn read<Asking: Query + Clone>(query: Asking, answers: &str) -> Result<Asking::Rows, Failed> {
        let mut at = Wall::spelled("2026-12-11T00:00:00Z").ok_or("the start is not a time")?;
        let recorded = Recordings::new(Json::read::<Vec<Answered>>(answers)?);
        Ok(Fetch::new(query).answer(&recorded, &mut at)??)
    }
}

impl Shown {
    fn by_line(text: &str) -> String {
        let Ok(lines) = Text::lined(text);
        let shown = lines.into_iter().map(|line| {
            let read = Read::complete(&Bytes::from(&format!("{line}\n")), Size::default());
            format!("{read:?}\n")
        });
        shown.collect()
    }
}

#[test]
fn every_fixture_line_reads_as_its_golden_classification() -> Result<ExitCode, Failed> {
    test_failure::golden!("tests/lines.txt").checked(Shown::by_line(FIXTURE))
}

#[test]
fn every_turn_opening_and_counted_call_reads_as_its_golden_step() -> Result<ExitCode, Failed> {
    test_failure::golden!("tests/steps.txt").checked(Shown::by_line(STEPS))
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
    let read = Turn::spelled;
    Passed::all([
        Passed::equal(&read(&ended), &Some(Turn::Ended)),
        Passed::equal(&read(&format!("{ended}{trailing}{trailing}")), &Some(Turn::Ended)),
        Passed::equal(&read(&going), &Some(Turn::Open)),
        Passed::equal(&read(&format!("{ended}{asked}")), &Some(Turn::Open)),
        Passed::equal(&read(&trailing), &Some(Turn::Open)),
        Passed::equal(&read(""), &Some(Turn::Open)),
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
fn a_task_id_reads_back_as_the_text_it_names() -> Result<ExitCode, Failed> {
    let named = |text: &str| text.parse::<TaskId>().map(|task| task.to_string());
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
    let task = |notice: &str| Body::spelled(notice)?.noticed().map(|read| read.to_string());
    let notice = "<task-notification>\n<task-id>bhyzfnpyp</task-id>\n<status>killed</status>\n</task-notification>";
    Passed::all([
        Passed::equal(&task(notice), &Some(String::from("bhyzfnpyp"))),
        Passed::equal(&task("<task-id>first</task-id><task-id>second</task-id>"), &Some(String::from("first"))),
        Passed::equal(&["<task-id></task-id>", "<task-id>open", "no notice here", ""].map(task), &[const { None }; 4]),
    ])
}

#[test]
fn a_command_is_read_for_what_it_runs_where_it_ends_and_how_it_opens() -> Result<ExitCode, Failed> {
    let said = "cd /w\ngit switch -c graph/next".parse::<Body>()?;
    let empty = "".parse::<Body>()?;
    let text = said.to_string();
    Passed::all([
        Passed::equal(&said.acts(Reach::Compound), &Act::read(&text, Reach::Compound)),
        Passed::equal(&said.acts(Reach::Compound).is_ok_and(|acts| acts.is_empty()), &false),
        Passed::equal(&said.directory(Reach::Compound), &Directory::after(&text, Reach::Compound)),
        Passed::equal(&said.directory(Reach::Compound).is_ok_and(|ended| ended != Directory::Started), &true),
        Passed::equal(&said.opening(), &Some(Text::new(String::from("cd /w")))),
        Passed::equal(&empty.opening(), &None),
        Passed::equal(&Location::from(&"/w/a.rs".parse::<Body>()?), &Location::from("/w/a.rs")),
    ])
}

#[test]
fn a_tool_s_name_reads_as_the_grammar_it_is_asked_for_and_a_working_directory_is_a_place() -> Result<ExitCode, Failed> {
    let name = ToolName::new(String::from("Bash"));
    let place = WorkingDirectory::new(String::from("/w"));
    Passed::all([
        Passed::equal(&name.read(), &Some(Text::new(String::from("Bash")))),
        Passed::equal(&name.read::<TaskFile>().is_some(), &true),
        Passed::equal(&ToolName::new(String::new()).read::<TaskFile>(), &None),
        Passed::equal(&Location::from(&place), &Location::from("/w")),
    ])
}

#[test]
fn a_task_file_s_stem_names_the_ids_its_task_may_be_stopped_by() -> Result<ExitCode, Failed> {
    let stops = |stem: &str, task: &str| -> Result<bool, Failed> {
        let tasks = BTreeSet::from([task.parse::<TaskId>()?]);
        Ok(TaskFile::spelled(stem).and_then(|file| file.stopped(&tasks)).is_some())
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
        Passed::equal(&["a/b", ""].map(TaskFile::spelled), &[None, None]),
    ])
}

#[test]
fn a_reply_under_eight_words_answers_the_lead_s_last_question_or_else_its_last_sentence() -> Result<ExitCode, Failed> {
    let body = str::parse::<Body>;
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
    let bare = |text: &str| text.parse::<Uuid>().is_ok();
    Passed::all([
        Passed::equal(&["abc", "_a-9"].map(bare), &[true; 2]),
        Passed::equal(&["msg:1", "a b", "-a", "", "abc\n"].map(bare), &[false; 5]),
    ])
}

#[test]
fn resuming_from_the_cursor_yields_every_record_exactly_once() -> Result<ExitCode, Failed> {
    let Ok(lines) = Text::lined(FIXTURE);
    let text = lines.into_iter().take(4).map(|line| format!("{line}\n")).collect::<Vec<String>>().concat();
    let bytes = |part: Option<&[u8]>| Bytes::new(part.unwrap_or_default().to_vec());
    let said = |read: &Read| -> Vec<String> {
        [Authorship::Owner, Authorship::Lead]
            .iter()
            .flat_map(|author| read.by(*author))
            .map(ToString::to_string)
            .collect()
    };
    let start = ReadTo::from("s1".parse::<SessionId>()?);
    Passed::all((0..=text.len()).map(|cut| {
        let given = bytes(text.as_bytes().get(..cut));
        let first = start.complete(&given);
        let reached = first.reached(&start).unwrap_or_else(|| start.clone());
        let resumed = given.whole_lines().to_string().len();
        let second = reached.complete(&bytes(text.as_bytes().get(resumed..)));
        let together: Vec<String> = said(&first).into_iter().chain(said(&second)).collect();
        Passed::equal(
            &(cut, together.as_slice()),
            &(cut, ["typed words", "first second"].map(str::to_owned).as_slice()),
        )
    }))
}

#[test]
fn the_cursors_the_store_holds_say_where_each_session_was_read_to() -> Result<ExitCode, Failed> {
    let session = str::parse::<SessionId>;
    let read = Stored::read(SessionCursors, r#"[{"Rows":[["s1",494]]}]"#)?;
    let none = Stored::read(SessionCursors, r#"[{"Rows":[]}]"#)?;
    let file = Location::from("s.jsonl");
    let from = |at: u64| ReadFrom::new(file.clone(), Size::new(at));
    Passed::all([
        Passed::equal(&ReadTo::from(session("s1")?).resumed(&read).reading(file.clone()), &from(494)),
        Passed::equal(&ReadTo::from(session("s2")?).resumed(&read).reading(file.clone()), &from(0)),
        Passed::equal(&ReadTo::from(session("s1")?).resumed(&none).reading(file.clone()), &from(0)),
    ])
}

#[test]
fn the_tasks_the_store_holds_are_the_ones_that_ended() -> Result<ExitCode, Failed> {
    let ended = Stored::read(EndedTasks, r#"[{"Rows":[["t1"],["t2"]]}]"#)?;
    let named: Vec<String> = ended.iter().map(ToString::to_string).collect();
    Passed::all([
        Passed::equal(&named, &["t1", "t2"].map(str::to_owned).to_vec()),
        Passed::equal(&Stored::read(EndedTasks, r#"[{"Rows":[]}]"#)?, &Vec::new()),
    ])
}

#[test]
fn a_read_is_filed_as_its_messages_its_steps_and_where_it_ended() -> Result<ExitCode, Failed> {
    let start = ReadTo::from("s9".parse::<SessionId>()?);
    let read = start.complete(&Bytes::from(STEPS));
    let shown = |rows: Vec<Prepared<Written>>| -> String {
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
    let stops = Read::complete(&Bytes::from(&text), Size::default()).stops();
    let blocked = stops.iter().cloned().filter_map(|stop| stop.fed_with("blocked")).count();
    let owner = "o1".parse::<Uuid>()?;
    let naming: Vec<bool> = stops.iter().map(|stop| stop.naming(&owner).is_some()).collect();
    let times = ["2026-01-01T00:02:00Z", "2026-01-01T00:03:00Z", "2026-01-01T00:04:00Z"];
    let later = times.map(|time| -> Result<bool, Failed> {
        let at = time.parse::<Instant>()?;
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
        let shown = |text: String| -> Vec<String> {
            let read = Read::complete(&Bytes::from(&text), Size::default());
            read.unrecognised().map(|unread| format!("{unread} {unread:?}")).collect()
        };
        let named = |tag: &str| {
            let placed = "uuid: Some(Uuid(\"8\")), parent: Some(Uuid(\"1\"))";
            vec![format!("{tag} Unrecognised {{ kind: Kind({tag:?}), {placed} }}")]
        };
        Passed::all([
            Passed::equal(&shown(unknown), &named(&kind)),
            Passed::equal(&shown(blocked), &named(&block)),
            Passed::equal(&Instant::spelled(&instant.to_string()), &Some(instant)),
            Passed::equal(&Kind::spelled(&known.to_string()), &Some(known)),
            Passed::equal(&SessionId::spelled(&session.to_string()), &Some(session)),
        ])
    })
}

#[test]
fn values_are_built_only_from_the_texts_they_admit() {
    let built = |text: &str| {
        [
            Instant::spelled(text).map(|made| made.to_string()),
            Kind::spelled(text).map(|made| made.to_string()),
            SessionId::spelled(text).map(|made| made.to_string()),
            Body::spelled(text).map(|made| made.to_string()),
            Values::from(vec![Value::Text(text.to_owned())])
                .taken()
                .and_then(Authorship::from_raw)
                .into_iter()
                .next()
                .map(|made| made.to_string()),
            AgentId::spelled(text).map(|made| made.to_string()),
        ]
    };
    let all = |text: &str, admitted: [u8; 6]| admitted.map(|admits| (admits == 1).then(|| text.to_owned()));
    assert_eq!(built(""), all("", [0, 0, 0, 1, 0, 0]));
    assert_eq!(built("s1"), all("s1", [1, 1, 1, 1, 0, 1]));
    assert_eq!(built("said\0plainly"), all("said\0plainly", [1, 1, 1, 0, 0, 1]));
    assert_eq!([built("owner"), built("lead")], [all("owner", [1; 6]), all("lead", [1; 6])]);
}
