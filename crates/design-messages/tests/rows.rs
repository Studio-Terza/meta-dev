use design_messages::{Day, LastSaid, Overran, Overruns, OwnerHistory, Reach, Said, SessionRecords, Undated};
use file_ports::Text;
use machine::{Answered, Asked, Commit, Fetch, Refusal, Request, Statement};
use newtype::{Guarded, Wrapping};
use store_ports::{Batch, Query, Value};
use timer_ports::Wall;
use transcript_ports::{
    Authorship, Blank, Body, EndedTasks, Malformed, ReadFailure, ReadTo, SessionCursors, SessionId, Unbare, Uuid,
};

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
fn the_cursors_the_store_holds_say_where_each_session_was_read_to() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let text = |said: &str| Value::Text(String::from(said));
        let row = vec![vec![text(SESSION), Value::Integer(494)]];
        let read = stored.read(SessionCursors, row)?;
        let none = stored.read(SessionCursors, Vec::new())?;
        let elsewhere = SessionId::try_new(String::from("another-session"))?;
        assert_eq!(ReadTo::from(Stored::session()?).resumed(&read).position(), 494);
        assert_eq!(ReadTo::from(elsewhere).resumed(&read).position(), 0);
        assert_eq!(ReadTo::from(Stored::session()?).resumed(&none).position(), 0);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn the_tasks_the_store_holds_are_the_ones_that_ended_and_the_ones_that_overran() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let text = |said: &str| Value::Text(String::from(said));
        let body = |said: &str| Body::try_new(String::from(said));
        let task = |named: &str| vec![text(named)];
        let tasks = stored.read(EndedTasks, vec![task("t1"), task("t2")])?;
        let tails = stored.read(Overruns, vec![task("a task that ran past its deadline")])?;
        let none = stored.read(EndedTasks, Vec::new())?;
        assert_eq!(
            tasks.iter().map(ToString::to_string).collect::<Vec<String>>(),
            vec![String::from("t1"), String::from("t2")]
        );
        assert_eq!(tails, vec![body("a task that ran past its deadline")?]);
        assert_eq!(none, Vec::new());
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
        let tasks = stored.committed(overran)?;
        assert_eq!(tasks.len(), 2);
        assert!(tasks.iter().any(|shown| shown.read().contains(r#"arguments: [Text("one task")]"#)));
        assert!(tasks.iter().any(|shown| shown.read().contains(r#"arguments: [Text("another task")]"#)));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}
