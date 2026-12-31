#![deny(clippy::wildcard_enum_match_arm)]

use std::process::ExitCode;
use test_failure::{Drawn, Failed, Passed};

use file_ports::{Bytes, Location, Naming, Size};
use grammar::Spelt;
use grammar::shell::{Act, Directory};
use json_ports::{Format, Json, Text};
use machine::{Answered, Commit, Fetch, ReadFrom, Recordings, Request};
use newtype::Newtype;
use store_ports::{Column, Query, Value, Values};
use timer_ports::Wall;
use transcript_ports::{
    Authorship, Body, Instant, ProjectSlug, Reach, Read, ReadTo, SessionCursors, SessionId, SessionRecords, ToolName,
    Uuid, WorkingDirectory,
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
            let read = Read::complete(&Bytes::from(&format!("{line}\n")), Size::new(0));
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
fn a_command_is_read_for_what_it_runs_and_where_it_ends() -> Result<ExitCode, Failed> {
    let said = "cd /w\ngit switch -c graph/next".parse::<Body>()?;
    let text = said.to_string();
    Passed::all([
        Passed::equal(&said.acts(), &Act::read(&text)),
        Passed::equal(&said.acts().is_ok_and(|acts| acts.is_empty()), &false),
        Passed::equal(&said.directory(), &Directory::after(&text)),
        Passed::equal(&said.directory().is_ok_and(|ended| ended != Directory::Started), &true),
        Passed::equal(&Location::from(&"/w/a.rs".parse::<Body>()?), &Location::from("/w/a.rs")),
    ])
}

#[test]
fn a_tool_s_name_reads_as_the_grammar_it_is_asked_for_and_a_working_directory_is_a_place() -> Result<ExitCode, Failed> {
    let name = ToolName::new(String::from("Bash"));
    let place = WorkingDirectory::new(String::from("/w"));
    Passed::all([
        Passed::equal(&name.read(), &Some(Text::new(String::from("Bash")))),
        Passed::equal(&Location::from(&place), &Location::from("/w")),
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
    let said =
        |read: &Read| -> Vec<String> { read.said().into_iter().map(|row| format!("{:?}", Commit::of(row))).collect() };
    let whole = said(&Read::complete(&Bytes::from(&text), Size::new(0)));
    let start = ReadTo::from("s1".parse::<SessionId>()?);
    Passed::all((0..=text.len()).map(|cut| {
        let given = bytes(text.as_bytes().get(..cut));
        let first = start.complete(&given);
        let reached = first.reached(&start).unwrap_or_else(|| start.clone());
        let resumed = given.whole_lines().to_string().len();
        let second = reached.complete(&bytes(text.as_bytes().get(resumed..)));
        let together: Vec<String> = said(&first).into_iter().chain(said(&second)).collect();
        Passed::equal(&(cut, together.len(), &together), &(cut, 2, &whole))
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
fn a_read_is_stored_as_its_messages_its_steps_and_where_it_ended_and_a_foreign_one_without_its_messages()
-> Result<ExitCode, Failed> {
    let start = ReadTo::from("s9".parse::<SessionId>()?);
    let stored = |reach: Reach| -> Result<String, Failed> {
        let read = start.complete(&Bytes::from(STEPS));
        let to = read.reached(&start).ok_or("the read moved the cursor on")?;
        Ok(format!("{:?}", Commit::of(SessionRecords::new(read, to, reach))))
    };
    let ended = format!(r#"[Text("s9"), Integer({})]"#, STEPS.len());
    let named = |told: &str| {
        ["INTO messages", r#"Text("sure")"#, "INTO openings", "INTO tool_uses", &ended].map(|part| told.contains(part))
    };
    Passed::all([
        Passed::equal(&named(&stored(Reach::Workspace)?), &[true; 5]),
        Passed::equal(&named(&stored(Reach::Foreign)?), &[false, false, true, true, true]),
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
    let stops = Read::complete(&Bytes::from(&text), Size::new(0)).stops();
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
fn values_rebuild_from_their_display() -> Result<ExitCode, Failed> {
    let cases = Drawn::of((Drawn::<Instant>::any(), Drawn::<SessionId>::any()));
    Passed::always(&cases, |(instant, session)| {
        Passed::all([
            Passed::equal(&Instant::spelled(&instant.to_string()), &Some(instant)),
            Passed::equal(&SessionId::spelled(&session.to_string()), &Some(session)),
        ])
    })
}

#[test]
fn values_are_built_only_from_the_texts_they_admit() {
    let built = |text: &str| {
        [
            Instant::spelled(text).map(|made| made.to_string()),
            SessionId::spelled(text).map(|made| made.to_string()),
            Body::spelled(text).map(|made| made.to_string()),
            Values::from(vec![Value::Text(text.to_owned())])
                .taken()
                .and_then(Authorship::from_raw)
                .into_iter()
                .next()
                .map(|made| made.to_string()),
        ]
    };
    let all = |text: &str, admitted: [u8; 4]| admitted.map(|admits| (admits == 1).then(|| text.to_owned()));
    assert_eq!(built(""), all("", [0, 0, 1, 0]));
    assert_eq!(built("s1"), all("s1", [1, 1, 1, 0]));
    assert_eq!(built("said\0plainly"), all("said\0plainly", [1, 1, 0, 0]));
    assert_eq!([built("owner"), built("lead")], [all("owner", [1; 4]), all("lead", [1; 4])]);
}
