use std::slice;

use design_messages::{
    Day, Entry, LastSaid, Messages, Number, Overran, Overruns, OwnerHistory, Reach, Said, SessionRecords, Through,
    Undated,
};
use file_ports::Text;
use json_ports::{Json, JsonFailure};
use machine::{Answered, Asked, Commit, Fetch, Refusal, Request, Statement};
use newtype::{Guarded, Newtype, Wrapping};
use store_ports::{Batch, Query, Value};
use timer_ports::Wall;
use transcript_ports::{Authorship, Blank, Body, Instant, Malformed, ReadFailure, ReadTo, SessionId, Unbare, Uuid};

const SESSION: &str = "a-session";
const AT: &str = "2026-12-11T00:00:00Z";
const TRANSCRIPT: &str = include_str!("said.jsonl");

#[derive(Debug, thiserror::Error)]
enum Unheld {
    #[error(transparent)]
    Blank(#[from] Blank),
    #[error(transparent)]
    Bare(#[from] Unbare),
    #[error(transparent)]
    Body(#[from] Malformed),
    #[error(transparent)]
    Dated(#[from] Undated),
    #[error(transparent)]
    Transcript(#[from] ReadFailure),
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(transparent)]
    Unlisted(#[from] JsonFailure),
    #[error("the fixtures name nothing the test asked them for")]
    Absent,
}

#[derive(Debug)]
struct Stored {
    now: Wall,
}

impl Stored {
    fn of() -> Result<Stored, Unheld> {
        Ok(Stored { now: Wall::read(AT).ok_or(Unheld::Absent)? })
    }

    fn read<Asking: Query + Clone>(&self, query: Asking, rows: Vec<Vec<Value>>) -> Result<Asking::Rows, Unheld> {
        Ok(Fetch::new(query).heard(&[Answered::Rows(rows)], self.now)?)
    }

    fn asked<Asking: Query + Clone>(&self, query: Asking) -> Result<Text, Unheld> {
        let Some(Asked::Fetched(statement)) = Fetch::new(query).asked(self.now).into_iter().next() else {
            return Err(Unheld::Absent);
        };
        Ok(Stored::shown(&statement))
    }

    fn committed<Writing: Batch>(&self, batch: Writing) -> Result<Vec<Text>, Unheld> {
        let Some(Asked::Committed(statements)) = Commit::of(batch).asked(self.now).into_iter().next() else {
            return Err(Unheld::Absent);
        };
        Ok(statements.iter().map(Stored::shown).collect())
    }

    fn shown(statement: &Statement) -> Text {
        Text::new(format!("{statement:?}"))
    }

    fn history(&self) -> Result<Vec<Said>, Unheld> {
        let text = |said: &str| Value::Text(String::from(said));
        let row = |uuid: &str, at: &str, said: &str| [SESSION, uuid, at, "owner", said].map(text).to_vec();
        let rows = vec![
            row("o1", "2026-12-11T00:01:00Z", "do it"),
            row("o2", "2026-12-11T00:02:00Z", "and sweep"),
            row("o3", "2026-12-11T00:03:00Z", "then stop"),
        ];
        self.read(OwnerHistory, rows)
    }

    fn session() -> Result<SessionId, Unheld> {
        Ok(SessionId::try_new(String::from(SESSION))?)
    }

    fn records(reach: Reach) -> Result<SessionRecords, Unheld> {
        let from = ReadTo::from(Stored::session()?);
        let read = from.complete(TRANSCRIPT.as_bytes())?;
        let to = read.reached(&from).ok_or(Unheld::Absent)?;
        Ok(SessionRecords::new(read, to, reach))
    }
}

#[test]
fn the_tasks_the_store_holds_are_the_ones_that_overran() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let named = "a task that ran past its deadline";
        let tails = stored.read(Overruns, vec![vec![Value::Text(String::from(named))]])?;
        assert_eq!(tails, vec![Body::try_new(String::from(named))?]);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn messages_name_each_message_once_and_part_a_history_into_theirs_and_the_rest() {
    let checked = || -> Result<(), Unheld> {
        let history = Stored::of()?.history()?;
        let of = |named: &[&str]| -> Result<Messages, Unheld> {
            let uuids = named.iter().map(|uuid| Uuid::try_new(String::from(*uuid)));
            Ok(uuids.collect::<Result<Vec<Uuid>, Unbare>>()?.into_iter().collect())
        };
        let shown = |said: Vec<Said>| said.iter().map(|each| each.short().to_string()).collect::<Vec<String>>();
        let first = Uuid::try_new(String::from("o1"))?;
        let excerpt = Body::try_new(String::from("do it"))?;
        let quote = history.iter().find_map(|said| said.quoted(&first, &excerpt)).ok_or(Unheld::Absent)?;
        let named = of(&["o3", "o1", "o3"])?;
        assert_eq!(named, of(&["o3", "o1"])?);
        assert_ne!(named, of(&["o3"])?);
        assert_eq!([of(&["o1"])?, of(&["o2", "o1"])?].into_iter().collect::<Messages>(), of(&["o1", "o2"])?);
        assert_eq!(named.shared(&of(&["o1", "o2"])?), of(&["o1"])?);
        assert_eq!(shown(named.among(&history)), ["o1", "o3"]);
        assert_eq!(shown(named.beyond(&history)), ["o2"]);
        assert_eq!(Messages::quoted(slice::from_ref(&quote)), of(&["o1"])?);
        assert_eq!(named.quoting(&quote), Some(&named));
        assert_eq!(of(&["o2"])?.quoting(&quote), None);
        assert_eq!(Messages::numbered(&[3, 0, 9, 1].map(Number::new), &history), of(&["o3", "o1"])?);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_message_is_placed_by_when_it_was_said() {
    let checked = || -> Result<(), Unheld> {
        let history = Stored::of()?.history()?;
        let shown = |said: Vec<Said>| said.iter().map(|each| each.short().to_string()).collect::<Vec<String>>();
        let through = Through::default().filing(history.get(..2).unwrap_or_default());
        let refiled = through.clone().filing(history.get(..1).unwrap_or_default());
        let second = Instant::try_new(String::from("2026-12-11T00:02:00Z"))?;
        let earlier = history.iter().filter(|said| said.earlier_than(&second).is_some()).cloned().collect();
        let head = r#""parentUuid":null,"sessionId":"s1","timestamp":"2026-12-11T00:02:00Z""#;
        let lead = format!(
            r#"{{"type":"assistant","uuid":"l1",{head},"message":{{"model":"claude","content":[{{"type":"text","text":"held"}}]}}}}"#
        );
        let fed = r#""message":{"content":"Stop hook feedback:\no3 2026-12-11 and more"}"#;
        let text = format!("{lead}\n{{\"type\":\"user\",\"uuid\":\"f1\",{head},{fed}}}\n");
        let stops = ReadTo::from(Stored::session()?).complete(text.as_bytes())?.stops();
        let stop = stops.first().ok_or(Unheld::Absent)?;
        let third: Messages = [Uuid::try_new(String::from("o3"))?].into_iter().collect();
        assert!(history.is_sorted());
        assert_eq!(shown(Through::default().since(&history)), ["o1", "o2", "o3"]);
        assert_eq!(shown(through.since(&history)), ["o3"]);
        assert_eq!(refiled, through);
        assert_eq!(shown(earlier), ["o1"]);
        assert_eq!(shown(Said::before(stop, &history)), ["o1"]);
        assert_eq!(Messages::shown_in(stop, &history), third);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_message_is_referred_to_by_the_start_of_its_uuid_and_listed_by_its_number() {
    let checked = || -> Result<(), Unheld> {
        let history = Stored::of()?.history()?;
        let referred = |prefix: &str| history.iter().filter(|said| said.referred(&prefix).is_some()).count();
        let listed = Json::Compact.written(&Entry::numbered(history.get(..2).unwrap_or_default()))?;
        assert_eq!(["o2", "o", "p", "o2-and-more"].map(referred), [1, 3, 0, 0]);
        assert_eq!(listed, r#"[{"n":1,"body":"do it"},{"n":2,"body":"and sweep"}]"#);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn what_the_owner_said_is_every_owner_message_with_the_lead_sentence_it_answered() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let text = |said: &str| Value::Text(String::from(said));
        let body = |said: &str| Body::try_new(String::from(said));
        let row = |uuid: &str, at: &str, author: &str, said: &str| [SESSION, uuid, at, author, said].map(text).to_vec();
        let rows = vec![
            row("l1", "2026-12-11T00:00:00Z", "lead", "Shall I merge the pull now? It is green."),
            row("o1", "2026-12-11T00:01:00Z", "owner", "yes do it"),
            row("o2", "2026-12-11T00:02:00Z", "owner", "and the sweep stays weekly, on demand only"),
        ];
        let history = stored.read(OwnerHistory, rows)?;
        let shown = |owned: &Said| format!("{} {owned}", owned.dated());
        let first = Uuid::try_new(String::from("o1"))?;
        let second = Uuid::try_new(String::from("o2"))?;
        let excerpt = body("do it")?;
        let unsaid = body("merge it")?;
        let quoted =
            history.first().and_then(|owned| owned.quoted(&first, &excerpt)).map(|quote| quote.cited().to_string());
        assert_eq!(
            history.iter().map(shown).collect::<Vec<String>>(),
            vec![
                String::from("o1, 2026-12-11 yes do it"),
                String::from("o2, 2026-12-11 and the sweep stays weekly, on demand only"),
            ]
        );
        assert_eq!(quoted, Some(String::from("o1 2026-12-11 do it (answering: Shall I merge the pull now?)")));
        assert_eq!(history.first().and_then(|owned| owned.quoted(&second, &excerpt)), None);
        assert_eq!(history.first().and_then(|owned| owned.quoted(&first, &unsaid)), None);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_message_is_cited_by_the_first_part_of_its_uuid_and_the_day_it_was_said() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let text = |said: &str| Value::Text(String::from(said));
        let cited = |uuid: &str, at: &str| -> Result<Vec<String>, Unheld> {
            let history = stored.read(OwnerHistory, vec![[SESSION, uuid, at, "owner", "do it"].map(text).to_vec()])?;
            Ok(history.iter().map(|owned| owned.dated().to_string()).collect())
        };
        assert_eq!(cited("5cac85ba-9070-4428-8bf1-c7b62215cee6", AT)?, vec![String::from("5cac85ba, 2026-12-11")]);
        assert_eq!(
            cited("5cac85ba9070", "2026-12-07T08:27:00.123+09:00")?,
            vec![String::from("5cac85ba9070, 2026-12-07")]
        );
        assert_eq!(cited("o1", "2026-12-07")?, vec![String::from("o1, 2026-12-07")]);
        assert_eq!(cited("o1", "2026-13-07T08:27:00Z")?, vec![String::from("o1, 2026-13-07T08:27:00Z")]);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_long_owner_reply_answers_nothing_and_a_quote_cites_only_the_message_it_is_in() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let text = |said: &str| Value::Text(String::from(said));
        let said = |spoken: &str| {
            let rows = vec![[SESSION, "o1", AT, "owner", spoken].map(text).to_vec()];
            stored.read(OwnerHistory, rows)
        };
        let long = said("merge it now and then sweep the whole workspace again")?;
        let short = said("do it")?;
        let excerpt = Body::try_new(String::from("do it"))?;
        let uuid = Uuid::try_new(String::from("o1"))?;
        let cited = |history: &[Said]| {
            history.first().and_then(|owned| owned.quoted(&uuid, &excerpt)).map(|quote| quote.cited().to_string())
        };
        assert_eq!(cited(&long), None);
        assert_eq!(cited(&short), Some(String::from("o1 2026-12-11 do it")));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn the_last_thing_the_lead_said_in_a_session_is_its_body_or_nothing() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let text = |said: &str| Value::Text(String::from(said));
        let body = |said: &str| Body::try_new(String::from(said));
        let row = [SESSION, "l1", AT, "lead", "the last line the lead wrote"].map(text).to_vec();
        let said = stored.read(LastSaid::from(Stored::session()?), vec![row])?;
        let none = stored.read(LastSaid::from(Stored::session()?), Vec::new())?;
        assert_eq!(said, Some(body("the last line the lead wrote")?));
        assert_eq!(none, None);
        assert!(
            stored
                .asked(LastSaid::from(Stored::session()?))?
                .read()
                .contains(r#"arguments: [Text("a-session"), Text("lead")]"#)
        );
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_day_is_written_as_a_year_a_month_and_a_day_and_nothing_else() {
    let checked = || -> Result<(), Unheld> {
        assert_eq!(Day::try_new(String::from("2026-12-11"))?.inner(), &String::from("2026-12-11"));
        assert!(Day::try_new(String::from("not a day")).is_err());
        assert!(Day::try_new(String::from("2026-13-41")).is_err());
        assert!(Day::try_new(String::from(AT)).is_err());
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn the_lines_and_steps_of_a_session_are_the_authors_the_kinds_and_the_rows_they_name() {
    let checked = || -> Result<(), Unheld> {
        let kept = Stored::records(Reach::Workspace)?;
        let foreign = Stored::records(Reach::Foreign)?;
        let kinds: Vec<String> = kept.unrecognised().map(ToString::to_string).collect();
        assert_eq!(kept.by(Authorship::Owner).count(), 1);
        assert_eq!(kept.by(Authorship::Lead).count(), 1);
        assert_eq!(kinds, vec![String::from("brand-new-kind")]);
        assert_eq!(foreign.by(Authorship::Owner).chain(foreign.by(Authorship::Lead)).count(), 0);
        assert_eq!(foreign.unrecognised().count(), 0);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_session_s_records_are_written_as_the_rows_its_lines_and_steps_name() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let kept = stored.committed(Stored::records(Reach::Workspace)?)?;
        let foreign = stored.committed(Stored::records(Reach::Foreign)?)?;
        let held = |rows: &[Text], named: &str| rows.iter().filter(|shown| shown.read().contains(named)).count();
        assert_eq!(kept.len(), 7);
        assert_eq!(foreign.len(), 4);
        assert_eq!(held(&kept, "INTO messages"), 2);
        assert_eq!(held(&kept, "INTO ended"), 1);
        assert_eq!(held(&kept, "calls (message, session, at, model"), 1);
        assert_eq!(held(&kept, "INTO tool_uses"), 1);
        assert_eq!(held(&kept, "INTO openings"), 1);
        assert_eq!(held(&kept, "cursors (session, read_to)"), 1);
        assert_eq!(held(&foreign, "INTO messages"), 0);
        let filed = |named: &str, under: &str| {
            kept.iter().filter(|shown| shown.read().contains(named) && shown.read().contains(under)).count()
        };
        assert!(kept.iter().any(|shown| shown.read().contains(r#"Text("o1"), Text("elsewhere"), Null"#)));
        assert!(kept.iter().any(|shown| shown.read().contains(r#"Text("a-session"), Integer(1034)"#)));
        assert_eq!(filed("calls (message, session", r#"Text("a-session")"#), 1);
        assert_eq!(filed("INTO openings", r#"Text("a-session")"#), 1);
        assert_eq!(filed("calls (message, session", r#"Text("elsewhere")"#), 0);
        assert_eq!(filed("INTO openings", r#"Text("elsewhere")"#), 0);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn every_task_that_overran_is_written_as_a_row_of_its_own() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let body = |said: &str| Body::try_new(String::from(said));
        let overran: Overran = [body("one task")?, body("another task")?].into_iter().collect();
        assert_eq!(overran.to_string(), "one task, another task");
        let tasks = stored.committed(overran)?;
        assert_eq!(tasks.len(), 2);
        assert!(tasks.iter().any(|shown| shown.read().contains(r#"arguments: [Text("one task")]"#)));
        assert!(tasks.iter().any(|shown| shown.read().contains(r#"arguments: [Text("another task")]"#)));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}
