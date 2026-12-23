#![deny(clippy::wildcard_enum_match_arm)]

use test_failure::{Drawn, Embedded, Failed, Passed};

use failure_derive::Embedded;
use file_ports::{Bytes, Joint, Location, Size, Text};
use grammar::lines::KeptLines;
use invariants::Ignoring;
use json_ports::Json;
use number_ports::Count;
use transcript_ports::{
    AgentId, Authorship, Body, Call, Cursor, Instant, Kind, Line, ProjectSlug, Read, Record, SessionId, Skipped, Step,
    TaskId, Turn, Unrecognised,
};

#[derive(thiserror::Error, Debug)]
enum Ignored {
    #[error("a text the check or parse refuses is the None the case expects")]
    Refused,
}

#[derive(Embedded)]
#[embedded("lines.jsonl", "steps.jsonl", "slugs.toml", "slugs.txt", "lines.txt", "steps.txt")]
struct Goldens;

impl Goldens {
    fn read(named: &Location) -> Text {
        let held = Goldens::tree().held().find(|held| held.path == *named);
        held.map_or_default(|found| found.text)
    }
}

#[derive(derive_more::Display, Debug)]
enum Told {
    #[display("{_0} after {_1}")]
    After(Text, Text),
    #[display(" [{_0}]")]
    Placed(Text),
    #[display("fed at {at}{placed}: {text}")]
    Fed { at: Text, placed: Text, text: Text },
    #[display("ended {_0}")]
    Ended(TaskId),
    #[display("unrecognised {_0}")]
    Unrecognised(Text),
    #[display("{author:?} {text} [{uuid} in {session} after {above:?} at {at}]")]
    Said { author: Authorship, text: Text, uuid: Text, session: Text, above: Option<Text>, at: Text },
    #[display("{id} {name} {target:?}")]
    Tool { id: Text, name: Text, target: Option<Text> },
    #[display("{message} [{spent}] {tools:?} {place:?}")]
    Called { message: Text, spent: Text, tools: Vec<Text>, place: Option<Text> },
}

struct Transcript;

impl Transcript {
    fn shown(line: Line) -> Vec<Text> {
        let edge = |skipped: &Skipped| {
            skipped
                .made(|uuid, parent| parent.map(|above| Text::told(&Told::After(Text::told(uuid), Text::told(above)))))
        };
        match line {
            Line::Said(record) => vec![Transcript::said(&record)],
            Line::Fed(fed) => fed.made(|placed, at, text| {
                let after = edge(placed).map_or_default(|after| Text::told(&Told::Placed(after)));
                vec![Text::told(&Told::Fed { at: Text::told(at), placed: after, text: Text::told(text) })]
            }),
            Line::Ended(task) => vec![Text::told(&Told::Ended(task))],
            Line::Skipped(skipped) => edge(&skipped).into_iter().collect(),
            Line::Unrecognised(unrecognised) => {
                let unknown: &Unrecognised = &unrecognised;
                let passing = unknown.passing().as_ref().and_then(edge);
                let said = unknown.made(|kind| Text::told(&Told::Unrecognised(Text::told(kind))));
                [said].into_iter().chain(passing).collect()
            }
        }
    }

    fn said(record: &Record) -> Text {
        record.made(|uuid, parent, session, at, author, text| {
            let above = parent.map(Text::told);
            let [said, named, held, moment] = [Text::told(text), Text::told(uuid), Text::told(session), Text::told(at)];
            Text::told(&Told::Said { author, text: said, uuid: named, session: held, above, at: moment })
        })
    }

    fn called(call: &Call) -> Text {
        let tools = call.tools().iter().map(|tool| {
            tool.made(|id, name, target| {
                let aimed = target.map(Text::told);
                Text::told(&Told::Tool { id: Text::told(id), name: Text::told(name), target: aimed })
            })
        });
        call.made(|message, _session, _at, _model, usage, place| {
            let spent =
                usage.made(|fresh, written, read, output| Joint::Listed.joining([fresh, written, read, output]));
            let standing = place.map(Text::told);
            Text::told(&Told::Called { message: Text::told(message), spent, tools: tools.collect(), place: standing })
        })
    }

    fn uuids(read: impl IntoIterator<Item = Line>) -> Vec<Text> {
        read.into_iter()
            .filter_map(|line| match line {
                Line::Said(record) => {
                    Some(record.made(|uuid, _parent, _session, _at, _author, _text| Text::told(uuid)))
                }
                Line::Fed(_) | Line::Ended(_) | Line::Skipped(_) | Line::Unrecognised(_) => None,
            })
            .collect()
    }
}

#[derive(Debug, serde::Deserialize)]
struct Slugs {
    workspaces: Vec<Location>,
}

#[test]
fn a_workspace_slugs_to_the_harness_project_directory_it_names() -> Result<Passed, Failed> {
    let slugs: Slugs = Goldens::tree().cases(&Location::from("slugs.toml"))?;
    let shown: Vec<String> = slugs
        .workspaces
        .iter()
        .map(|workspace| format!("{:?}: {}\n", workspace.to_string(), ProjectSlug::from(workspace)))
        .collect();
    Goldens::tree().golden(&Location::from("slugs.txt")).checked(shown.concat())
}

#[test]
fn every_fixture_line_reads_as_its_golden_classification() -> Result<Passed, Failed> {
    let fixture = Goldens::read(&Location::from("lines.jsonl"));
    let read = Read::complete(&Bytes::from(&fixture), Cursor::default());
    let shown = read.into_iter().flat_map(Transcript::shown).map(|class| format!("{class}\n"));
    Goldens::tree().golden(&Location::from("lines.txt")).checked(Joint::Run.joining(shown))
}

#[test]
fn every_turn_opening_and_counted_call_reads_as_its_golden_step() -> Result<Passed, Failed> {
    let steps = Goldens::read(&Location::from("steps.jsonl"));
    let read = Read::complete(&Bytes::from(&steps), Cursor::default());
    let shown = read.steps().iter().map(|step| Ok(format!("{}\n", Json::Compact.written(step)?)));
    Goldens::tree().golden(&Location::from("steps.txt")).checked(shown.collect::<Result<String, Failed>>()?)
}

#[test]
fn every_counted_call_says_its_usage_tools_and_place_under_its_own_names() -> Result<Passed, Failed> {
    let steps = Goldens::read(&Location::from("steps.jsonl"));
    let read = Read::complete(&Bytes::from(&steps), Cursor::default());
    let called = |step: &Step| match step {
        Step::Called(call) => Some(Transcript::called(call)),
        Step::Opened(_) => None,
    };
    let calls: Vec<Text> = read.steps().iter().filter_map(called).collect();
    Passed::all([
        Passed::equal(&read.lines().len(), &34),
        Passed::equal(
            &calls,
            &vec![
                Text::from("msg_1 [3, 200, 1000, 40] [] Some(\"/work/wt-ledger\")"),
                Text::from(
                    "msg_1 [3, 200, 1000, 90] [\"t1 Bash Some(\\\"cargo test --workspace\\\")\"] Some(\"/work/wt-ledger\")",
                ),
                Text::from(
                    "msg_2 [1, 0, 0, 5] [\"t2 Read Some(\\\"/work/wt-ledger/src/lib.rs\\\")\", \"t3 Grep None\", \"t4 TaskList None\"] None",
                ),
                Text::from("msg_5 [10, 0, 0, 7] [\"t5 Edit Some(\\\"/work/a.rs\\\")\"] Some(\"/work\")"),
                Text::from("msg_26 [0, 1, 0, 7] [] Some(\"/work/wt-ledger\")"),
            ],
        ),
    ])
}

#[test]
fn a_tail_ends_its_turn_when_the_last_entry_that_is_not_a_prompt_snapshot_ended_it() -> Result<Passed, Failed> {
    let head = "\"uuid\":\"9\",\"parentUuid\":\"1\",\"sessionId\":\"s1\",\"timestamp\":\"2026-01-01T00:00:09Z\"";
    let ended = format!(
        "{{\"type\":\"assistant\",{head},\"message\":{{\"model\":\"claude\",\"content\":[],\"stop_reason\":\"end_turn\"}}}}\n"
    );
    let going = format!(
        "{{\"type\":\"assistant\",{head},\"message\":{{\"model\":\"claude\",\"content\":[],\"stop_reason\":\"tool_use\"}}}}\n"
    );
    let trailing = format!("{{\"type\":\"attachment\",{head},\"attachment\":{{\"type\":\"prompt_snapshot\"}}}}\n");
    let asked = format!("{{\"type\":\"user\",{head},\"message\":{{\"content\":\"and again\"}}}}\n");
    let turn = |entries: &[&String]| Turn::from(&Joint::Run.joining(entries));
    Passed::all([
        Passed::equal(&turn(&[&ended]), &Turn::Ended),
        Passed::equal(&turn(&[&ended, &trailing, &trailing]), &Turn::Ended),
        Passed::equal(&turn(&[&going]), &Turn::Open),
        Passed::equal(&turn(&[&ended, &asked]), &Turn::Open),
        Passed::equal(&turn(&[&trailing]), &Turn::Open),
        Passed::equal(&turn(&[]), &Turn::Open),
    ])
}

#[test]
fn a_short_owner_reply_answers_the_lead_s_last_question_and_a_long_one_answers_nothing() -> Result<Passed, Failed> {
    let said = |words: usize| Body::try_new(Joint::Words.joining(["yes"; 16].iter().take(words)));
    let lead = Body::try_new(Text::from("The sweep is green. Shall I merge it now?"))?;
    let answered = |words: usize| {
        said(words).and_then(|reply| reply.answered(Some(&lead))).map(|asked| asked.map(|body| body.to_string()))
    };
    let unasked = Body::try_new(Text::from("The sweep is green. I will hold."))?;
    let alone = Body::try_new(Text::from("yes"))?;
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
fn a_session_is_named_by_the_stem_of_the_transcript_file_it_was_read_from() -> Result<Passed, Failed> {
    let named = |path: &str| SessionId::transcript(&Location::from(path)).map(|session| session.to_string());
    Passed::all([
        Passed::equal(&named("/p/-h-work/a-session.jsonl"), &Some(String::from("a-session"))),
        Passed::equal(&named("/p/-h-work/a-session.txt"), &None),
        Passed::equal(&named("/p/-h-work/a-session"), &None),
        Passed::equal(&named("/p/-h-work/.jsonl"), &None),
    ])
}

#[test]
fn a_task_id_reads_back_as_the_text_it_names() -> Result<Passed, Failed> {
    let named = |text: &str| TaskId::try_new(Text::from(text)).map(|task| task.to_string());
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
fn a_body_gives_the_words_quoted_from_it_and_no_others() -> Result<Passed, Failed> {
    let said = Body::try_new(Text::from("Shall I merge it now?"))?;
    let [within, beyond, silent] = ["merge it", "merge them", ""].map(|words| Body::try_new(Text::from(words)));
    let quoted = [within?, beyond?, silent?].map(|quote| said.excerpt(&quote).map(|body| body.to_string()));
    Passed::equal(&quoted, &[Some(String::from("merge it")), None, None])
}

#[test]
fn a_cursor_is_the_size_already_read() -> Result<Passed, Failed> {
    Passed::equal(&Size::from(Cursor::new(Count::new(7))), &Size::new(7))
}

#[test]
fn resuming_from_the_cursor_yields_every_record_exactly_once() -> Result<Passed, Failed> {
    let fixture = Goldens::read(&Location::from("lines.jsonl"));
    let bytes: Vec<u8> =
        KeptLines::from(&fixture).into_iter().take(4).flat_map(|line| line.to_string().into_bytes()).collect();
    let read =
        |held: Option<&[u8]>, cursor: Cursor| Read::complete(&Bytes::new(held.unwrap_or_default().to_vec()), cursor);
    Passed::all((0..=bytes.len()).map(|cut| {
        let first = read(bytes.get(..cut), Cursor::default());
        let resumed: usize = first.reached(|cursor| cursor.to_string()).parse()?;
        let second = first.reached(|cursor| read(bytes.get(resumed..), cursor));
        let together: Vec<Text> = Transcript::uuids(first).into_iter().chain(Transcript::uuids(second)).collect();
        Passed::equal(&(cut, together.as_slice()), &(cut, ["1", "2"].map(Text::from).as_slice()))
    }))
}

#[test]
fn unknown_kinds_and_blocks_are_unrecognised_and_values_rebuild_from_their_display() -> Result<Passed, Failed> {
    let cases =
        Drawn::of((Drawn::of("[a-z]{1,8}-unheard"), Drawn::of("[a-z]{1,8}_unheard"), Drawn::of("[a-z0-9:-]{1,16}")));
    Passed::always(&cases, |(kind, block, named)| {
        let head = "\"uuid\":\"8\",\"parentUuid\":\"1\",\"sessionId\":\"s1\",\"timestamp\":\"2026-01-01T00:00:08Z\"";
        let unknown = format!("{{\"type\":\"{kind}\",{head},\"message\":{{\"content\":\"hi\"}}}}\n");
        let blocked = format!(
            "{{\"type\":\"assistant\",{head},\"message\":{{\"model\":\"claude\",\"content\":[{{\"type\":\"{block}\"}}]}}}}\n"
        );
        let shown = |text: String| {
            let read = Read::complete(&Bytes::from(&text), Cursor::default());
            read.into_iter().flat_map(Transcript::shown).collect::<Vec<Text>>()
        };
        let classed = |class: String| vec![Text::new(format!("unrecognised {class}")), Text::from("8 after 1")];
        let reads = |made: Option<String>| Passed::equal(&made.as_deref(), &Some(named.as_str()));
        Passed::all([
            Passed::equal(&shown(unknown), &classed(kind)),
            Passed::equal(&shown(blocked), &classed(block)),
            reads(Instant::try_new(Text::told(&named)).ignoring(Ignored::Refused).map(|made| made.to_string())),
            reads(Kind::try_new(Text::told(&named)).ignoring(Ignored::Refused).map(|made| made.to_string())),
            reads(SessionId::try_new(Text::told(&named)).ignoring(Ignored::Refused).map(|made| made.to_string())),
        ])
    })
}

#[test]
fn values_are_built_only_from_the_texts_they_admit() {
    let built = |text: &str| {
        [
            Instant::try_new(Text::from(text)).ignoring(Ignored::Refused).map(|made| made.to_string()),
            Kind::try_new(Text::from(text)).ignoring(Ignored::Refused).map(|made| made.to_string()),
            SessionId::try_new(Text::from(text)).ignoring(Ignored::Refused).map(|made| made.to_string()),
            Body::try_new(Text::from(text)).ignoring(Ignored::Refused).map(|made| made.to_string()),
            text.parse::<Authorship>().ignoring(Ignored::Refused).map(|made| made.to_string()),
            AgentId::try_new(Text::from(text)).ignoring(Ignored::Refused).map(|made| made.to_string()),
        ]
    };
    let all = |text: &str, admitted: [u8; 6]| admitted.map(|admits| (admits == 1).then(|| text.to_owned()));
    assert_eq!(built(""), all("", [0, 0, 0, 1, 0, 0]));
    assert_eq!(built("s1"), all("s1", [1, 1, 1, 1, 0, 1]));
    assert_eq!(built("said\0plainly"), all("said\0plainly", [1, 1, 1, 0, 0, 1]));
    assert_eq!([built("owner"), built("lead")], [all("owner", [1; 6]), all("lead", [1; 6])]);
}
