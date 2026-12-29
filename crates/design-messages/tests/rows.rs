use design_messages::{
    Branchings, CallSpent, Cited, Cursors, Day, DayCalls, DayTools, DetailId, EndedTasks, Headed, LastSaid, Millis,
    Overran, Overruns, OwnerHistory, ProjectName, PullDetail, PullDetails, PullId, PullRow, Pulls, Reach, Said,
    SessionCursors, SessionRecords, Standing, ToolSpent, Undated, Worked,
};
use file_ports::Text;
use machine::{Answered, Asked, Commit, Fetch, Refusal, Request, Statement};
use newtype::{Guarded, Newtype, Wrapping};
use store_ports::{Batch, Query, Value};
use timer_ports::Wall;
use transcript_ports::{
    Blank, Body, Cursor, Instant, Malformed, Negative, Offset, Read, ReadFailure, SessionId, Spend, Unbare, Uuid,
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
    Offset(#[from] Negative),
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
        Ok(Fetch::new(query).heard(&Answered::Rows(Ok(rows)), self.now)?)
    }

    fn asked<Asking: Query + Clone>(&self, query: Asking) -> Result<Text, Unheld> {
        let Asked::Fetched(statement) = Fetch::new(query).asked(self.now) else {
            return Err(Unheld::Absent);
        };
        Ok(Stored::shown(&statement))
    }

    fn committed<Writing: Batch>(&self, batch: Writing) -> Result<Vec<Text>, Unheld> {
        let Asked::Committed(statements) = Commit::of(batch).asked(self.now) else {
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

    fn transcript() -> Result<Read, Unheld> {
        Ok(Read::complete(TRANSCRIPT.as_bytes(), Cursor::new(Offset::try_new(0)?))?)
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
        assert_eq!(read.resuming(&Stored::session()?).to_string(), String::from("494"));
        assert_eq!(read.resuming(&elsewhere), Cursor::default());
        assert_eq!(none.resuming(&Stored::session()?), Cursor::default());
        assert_eq!(Cursors::default().resuming(&Stored::session()?), Cursor::default());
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
        let shown = |owned: &Said| {
            let uuid: &Uuid = owned.as_ref();
            let at: &Instant = owned.as_ref();
            let spoken: &Body = owned.as_ref();
            format!("{uuid} {at} {spoken}")
        };
        let first = Uuid::try_new(String::from("o1"))?;
        let second = Uuid::try_new(String::from("o2"))?;
        let excerpt = body("do it")?;
        let unsaid = body("merge it")?;
        let quoted =
            history.first().and_then(|owned| owned.quoted(&first, &excerpt)).map(|quote| quote.cited().to_string());
        assert_eq!(
            history.iter().map(shown).collect::<Vec<String>>(),
            vec![
                String::from("o1 2026-12-11T00:01:00Z yes do it"),
                String::from("o2 2026-12-11T00:02:00Z and the sweep stays weekly, on demand only"),
            ]
        );
        assert_eq!(quoted, Some(String::from("o1 2026-12-11 do it (answering: Shall I merge the pull now?)")));
        assert_eq!(history.first().and_then(|owned| owned.quoted(&second, &excerpt)), None);
        assert_eq!(history.first().and_then(|owned| owned.quoted(&first, &unsaid)), None);
        let short = |uuid: &str| Uuid::try_new(uuid.to_owned()).map(|read| Cited::short(&read).to_string());
        assert_eq!(short("5cac85ba-9070-4428-8bf1-c7b62215cee6")?, String::from("5cac85ba"));
        assert_eq!(short("5cac85ba9070")?, String::from("5cac85ba9070"));
        assert_eq!(short("o1")?, String::from("o1"));
        let day = |at: &str| Instant::try_new(at.to_owned()).map(|read| Cited::day(&read).to_string());
        assert_eq!(day(AT)?, String::from("2026-12-11"));
        assert_eq!(day("2026-12-07T08:27:00.123+09:00")?, String::from("2026-12-07"));
        assert_eq!(day("2026-12-07")?, String::from("2026-12-07"));
        assert_eq!(day("2026-13-07T08:27:00Z")?, String::from("2026-13-07T08:27:00Z"));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_long_owner_reply_answers_nothing_and_a_quote_cites_only_the_message_it_is_in() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let text = |said: &str| Value::Text(String::from(said));
        let body = |said: &str| Body::try_new(String::from(said));
        let said = |spoken: &str| {
            let rows = vec![[SESSION, "o1", AT, "owner", spoken].map(text).to_vec()];
            stored.read(OwnerHistory, rows)
        };
        let long = said("merge it now and then sweep the whole workspace again")?;
        let short = said("do it")?;
        let excerpt = body("do it")?;
        let cited = |history: &[Said]| {
            history.first().and_then(|owned| {
                let uuid: &Uuid = owned.as_ref();
                owned.quoted(uuid, &excerpt).map(|quote| quote.cited().to_string())
            })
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
fn a_day_s_calls_and_tool_uses_are_read_back_with_every_column_the_store_holds() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let text = |said: &str| Value::Text(String::from(said));
        let called = vec![
            text("m1"),
            text(SESSION),
            text(AT),
            text("claude-opus-5"),
            Value::Integer(11),
            Value::Integer(22),
            Value::Integer(33),
            Value::Integer(44),
            text("/w"),
            text("o1"),
            text("owner"),
            Value::Integer(5000),
        ];
        let bare = vec![
            text("m2"),
            text(SESSION),
            text(AT),
            text("claude-opus-5"),
            Value::Integer(1),
            Value::Integer(2),
            Value::Integer(3),
            Value::Integer(4),
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
        ];
        let day = Day::try_new(String::from("2026-12-11"))?;
        let spent = stored.read(DayCalls::from(Some(day.clone())), vec![called, bare])?;
        let used = stored.read(
            DayTools::from(None),
            vec![vec![text("m1"), text("Bash"), text("git worktree add")], vec![text("m2"), text("Read"), Value::Null]],
        )?;
        let shown = |call: &CallSpent| {
            format!(
                "{} {} {} {} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
                call.message().inner(),
                call.session(),
                call.at(),
                call.model().inner(),
                call.spent(Spend::Fresh),
                call.spent(Spend::Written),
                call.spent(Spend::Read),
                call.spent(Spend::Output),
                call.place().map(|place| place.inner().clone()),
                call.opening().map(ToString::to_string),
                call.trigger().map(|trigger| trigger.to_string()),
                call.elapsed()
            )
        };
        let used_by = |tool: &ToolSpent| {
            format!("{} {} {:?}", tool.message().inner(), tool.name().inner(), tool.target().map(ToString::to_string))
        };
        assert_eq!(
            spent.iter().map(shown).collect::<Vec<String>>(),
            vec![
                format!(
                    "m1 {SESSION} {AT} claude-opus-5 Tokens(11) Tokens(22) Tokens(33) Tokens(44) Some(\"/w\") Some(\"o1\") Some(\"owner\") Some(Millis(5000))"
                ),
                format!("m2 {SESSION} {AT} claude-opus-5 Tokens(1) Tokens(2) Tokens(3) Tokens(4) None None None None"),
            ]
        );
        assert_eq!(
            used.iter().map(used_by).collect::<Vec<String>>(),
            vec![String::from("m1 Bash Some(\"git worktree add\")"), String::from("m2 Read None")]
        );
        assert!(stored.asked(DayCalls::from(Some(day.clone())))?.read().contains(r#"arguments: [Text("2026-12-11")]"#));
        assert!(stored.asked(DayTools::from(None))?.read().contains("arguments: [Null]"));
        assert!(Day::try_new(String::from("not a day")).is_err());
        assert!(Day::try_new(String::from("2026-13-41")).is_err());
        assert!(Day::try_new(String::from(AT)).is_err());
        assert_eq!(day.inner(), &String::from("2026-12-11"));
        assert_eq!(Millis::default(), Millis::new(0));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn the_pulls_and_details_the_store_holds_read_back_as_the_rows_they_were_written_from() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let text = |said: &str| Value::Text(String::from(said));
        let pulls = vec![
            vec![Value::Integer(851), text("architecture/own-tests"), text("open")],
            vec![Value::Integer(850), text("architecture/own-crate"), text("merged")],
        ];
        let details = vec![vec![Value::Integer(851), text("architecture"), Value::Integer(10)]];
        let read = stored.read(Pulls, pulls)?;
        let detailed = stored.read(PullDetails, details)?;
        let shown = |pull: &PullRow| format!("{} {} {}", pull.number().inner(), pull.branch().inner(), pull.state());
        let detailing = |detail: &PullDetail| {
            format!("{} {} {}", detail.pull().inner(), detail.project().inner(), detail.detail().inner())
        };
        assert_eq!(
            read.iter().map(shown).collect::<Vec<String>>(),
            vec![String::from("851 architecture/own-tests open"), String::from("850 architecture/own-crate merged")]
        );
        assert_eq!(detailed.iter().map(detailing).collect::<Vec<String>>(), vec![String::from("851 architecture 10")]);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn every_branching_the_store_holds_says_where_and_when_a_worktree_was_made() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let text = |said: &str| Value::Text(String::from(said));
        let row = vec![vec![text("/w"), text(AT), text("git worktree add --detach /w/wt-tests origin/main")]];
        let branchings = stored.read(Branchings, row)?;
        let shown = branchings
            .iter()
            .map(|branching| format!("{} {} {}", branching.place().inner(), branching.at(), branching.target()))
            .collect::<Vec<String>>();
        assert_eq!(shown, vec![format!("/w {AT} git worktree add --detach /w/wt-tests origin/main")]);
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn the_lines_and_steps_of_a_session_are_the_authors_the_kinds_and_the_rows_they_name() {
    let checked = || -> Result<(), Unheld> {
        let read = Stored::transcript()?;
        let kept = SessionRecords::read(&Stored::session()?, &read, Reach::Workspace);
        let foreign = SessionRecords::read(&Stored::session()?, &read, Reach::Foreign);
        let authors: Vec<String> = kept.authors().map(|author| author.to_string()).collect();
        let kinds: Vec<String> = kept.unrecognised().iter().map(ToString::to_string).collect();
        assert_eq!(authors, vec![String::from("owner"), String::from("lead")]);
        assert_eq!(kinds, vec![String::from("brand-new-kind")]);
        assert_eq!(foreign.authors().count(), 0);
        assert_eq!(foreign.unrecognised().len(), 0);
        assert_eq!(read.cursor().to_string(), String::from("1034"));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}

#[test]
fn a_session_s_records_are_written_as_the_rows_its_lines_and_steps_name() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let read = Stored::transcript()?;
        let kept = stored.committed(SessionRecords::read(&Stored::session()?, &read, Reach::Workspace))?;
        let foreign = stored.committed(SessionRecords::read(&Stored::session()?, &read, Reach::Foreign))?;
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
fn a_pull_an_overrun_and_a_detail_are_written_with_the_arguments_their_rows_hold() {
    let checked = || -> Result<(), Unheld> {
        let stored = Stored::of()?;
        let body = |said: &str| Body::try_new(String::from(said));
        let worked = Worked::new(
            vec![PullRow::new(PullId::new(851), Headed::new(String::from("architecture/own-tests")), Standing::Open)],
            vec![PullDetail::new(PullId::new(851), ProjectName::new(String::from("architecture")), DetailId::new(10))],
        );
        let overran = Overran::from(vec![body("one task")?, body("another task")?]);
        let written = stored.committed(worked)?;
        let tasks = stored.committed(overran)?;
        assert_eq!(written.len(), 2);
        assert!(
            written
                .iter()
                .any(|shown| shown.read().contains(r#"Integer(851), Text("architecture/own-tests"), Text("open")"#))
        );
        assert!(
            written.iter().any(|shown| shown.read().contains(r#"Integer(851), Text("architecture"), Integer(10)"#))
        );
        assert_eq!(tasks.len(), 2);
        assert!(tasks.iter().any(|shown| shown.read().contains(r#"arguments: [Text("one task")]"#)));
        assert!(tasks.iter().any(|shown| shown.read().contains(r#"arguments: [Text("another task")]"#)));
        Ok(())
    };
    assert_eq!(checked().map_err(|why| why.to_string()), Ok(()));
}
