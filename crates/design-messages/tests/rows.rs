use std::process::ExitCode;

use design_messages::{
    Branchings, CallSpent, Cited, Cursors, Day, DayCalls, DayTools, DetailId, EndedTasks, Headed, LastSaid, Millis,
    Overran, Overruns, OwnerHistory, ProjectName, PullDetail, PullDetails, PullId, PullRow, Pulls, Reach, Said,
    SessionCursors, SessionRecords, Standing, ToolSpent, Worked,
};
use machine::{Answered, Commit, Fetch, Refusal, Request};
use newtype::Wrapping;
use store_ports::{Batch, Query, Value};
use test_failure::{Failed, Passed, Text};
use timer_ports::Wall;
use transcript_ports::{Body, Cursor, Instant, Offset, Read, SessionId, Spend, Uuid};

const SESSION: &str = "a-session";
const AT: &str = "2026-12-11T00:00:00Z";
const TRANSCRIPT: &str = include_str!("said.jsonl");

#[derive(Debug)]
struct Stored {
    now: Wall,
}

impl Stored {
    fn of() -> Result<Stored, Failed> {
        Ok(Stored { now: Wall::read(AT).ok_or("the hour the store is read at")? })
    }

    fn read<Asking: Query + Clone>(&self, query: Asking, rows: Vec<Vec<Value>>) -> Result<Asking::Rows, Refusal> {
        Fetch(query).heard(&Answered::Rows(Ok(rows)), self.now)
    }

    fn asked<Asking: Query + Clone>(&self, query: Asking) -> Text {
        Text::new(format!("{:?}\n", Fetch(query).asked(self.now)))
    }

    fn committed<Writing: Batch>(&self, batch: Writing) -> Text {
        Text::new(format!("{:?}\n", Commit::of(batch).asked(self.now)))
    }

    fn session() -> Result<SessionId, Failed> {
        Ok(SessionId::try_new(String::from(SESSION))?)
    }

    fn body(said: &Text) -> Result<Body, Failed> {
        Ok(Body::try_new(said.read().to_owned())?)
    }

    fn text(said: &Text) -> Value {
        Value::Text(said.read().to_owned())
    }

    fn said(said: &Text) -> Result<Said, Failed> {
        let rows = vec![vec![
            Stored::text(&Text::new(String::from(SESSION))),
            Stored::text(&Text::new(String::from("o1"))),
            Stored::text(&Text::new(String::from(AT))),
            Stored::text(&Text::new(String::from("owner"))),
            Stored::text(said),
        ]];
        let history = Stored::of()?.read(OwnerHistory, rows)?;
        Ok(history.into_iter().next().ok_or("one owner message")?)
    }

    fn transcript() -> Result<Read, Failed> {
        Ok(Read::complete(TRANSCRIPT.as_bytes(), Cursor::new(Offset::try_new(0)?))?)
    }
}

#[test]
fn the_cursors_the_store_holds_say_where_each_session_was_read_to() -> Result<ExitCode, Failed> {
    let stored = Stored::of()?;
    let row = vec![vec![Stored::text(&Text::new(String::from(SESSION))), Value::Integer(494)]];
    let read = stored.read(SessionCursors, row)?;
    let none = stored.read(SessionCursors, Vec::new())?;
    let elsewhere = SessionId::try_new(String::from("another-session"))?;
    Passed::all([
        Passed::equal(&read.resuming(&Stored::session()?).to_string(), &String::from("494")),
        Passed::equal(&read.resuming(&elsewhere), &Cursor::default()),
        Passed::equal(&none.resuming(&Stored::session()?), &Cursor::default()),
        Passed::equal(&Cursors::default().resuming(&Stored::session()?), &Cursor::default()),
    ])
}

#[test]
fn the_tasks_the_store_holds_are_the_ones_that_ended_and_the_ones_that_overran() -> Result<ExitCode, Failed> {
    let stored = Stored::of()?;
    let task = |named: &str| vec![Stored::text(&Text::new(String::from(named)))];
    let tasks = stored.read(EndedTasks, vec![task("t1"), task("t2")])?;
    let tails = stored.read(Overruns, vec![task("a task that ran past its deadline")])?;
    let none = stored.read(EndedTasks, Vec::new())?;
    Passed::all([
        Passed::equal(
            &tasks.iter().map(|ended| AsRef::<str>::as_ref(ended).to_owned()).collect::<Vec<String>>(),
            &vec![String::from("t1"), String::from("t2")],
        ),
        Passed::equal(&tails, &vec![Stored::body(&Text::new(String::from("a task that ran past its deadline")))?]),
        Passed::equal(&none, &Vec::new()),
    ])
}

#[test]
fn what_the_owner_said_is_every_owner_message_with_the_lead_sentence_it_answered() -> Result<ExitCode, Failed> {
    let stored = Stored::of()?;
    let row = |uuid: &str, at: &str, author: &str, body: &str| {
        [SESSION, uuid, at, author, body].map(|said| Stored::text(&Text::new(String::from(said)))).to_vec()
    };
    let rows = vec![
        row("l1", "2026-12-11T00:00:00Z", "lead", "Shall I merge the pull now? It is green."),
        row("o1", "2026-12-11T00:01:00Z", "owner", "yes do it"),
        row("o2", "2026-12-11T00:02:00Z", "owner", "and the sweep stays weekly, on demand only"),
    ];
    let history = stored.read(OwnerHistory, rows)?;
    let shown = |owned: &Said| {
        let uuid: &Uuid = owned.as_ref();
        let at: &Instant = owned.as_ref();
        let body: &Body = owned.as_ref();
        format!("{uuid} {at} {body}")
    };
    let first = Uuid::try_new(String::from("o1"))?;
    let second = Uuid::try_new(String::from("o2"))?;
    let excerpt = Stored::body(&Text::new(String::from("do it")))?;
    let unsaid = Stored::body(&Text::new(String::from("merge it")))?;
    let quoted =
        history.first().and_then(|owned| owned.quoted(&first, &excerpt)).map(|quote| quote.cited().to_string());
    Passed::all([
        Passed::equal(
            &history.iter().map(shown).collect::<Vec<String>>(),
            &vec![
                String::from("o1 2026-12-11T00:01:00Z yes do it"),
                String::from("o2 2026-12-11T00:02:00Z and the sweep stays weekly, on demand only"),
            ],
        ),
        Passed::equal(&quoted, &Some(String::from("o1 2026-12-11 do it (answering: Shall I merge the pull now?)"))),
        Passed::equal(&history.first().and_then(|owned| owned.quoted(&second, &excerpt)), &None),
        Passed::equal(&history.first().and_then(|owned| owned.quoted(&first, &unsaid)), &None),
        Passed::equal(&Cited::short(&first).to_string(), &String::from("o1")),
        Passed::equal(&Cited::day(&Instant::try_new(String::from(AT))?).to_string(), &String::from("2026-12-11")),
    ])
}

#[test]
fn a_long_owner_reply_answers_nothing_and_a_quote_cites_only_the_message_it_is_in() -> Result<ExitCode, Failed> {
    let long = Stored::said(&Text::new(String::from("merge it now and then sweep the whole workspace again")))?;
    let short = Stored::said(&Text::new(String::from("do it")))?;
    let quoted = |owned: &Said| {
        let uuid: &Uuid = owned.as_ref();
        let excerpt = Body::try_new(String::from("do it"));
        excerpt.map(|said| owned.quoted(uuid, &said).map(|quote| quote.cited().to_string()))
    };
    Passed::all([
        Passed::equal(&quoted(&long).map_err(|malformed| malformed.to_string()), &Ok(None)),
        Passed::equal(
            &quoted(&short).map_err(|malformed| malformed.to_string()),
            &Ok(Some(String::from("o1 2026-12-11 do it"))),
        ),
    ])
}

#[test]
fn the_last_thing_the_lead_said_in_a_session_is_its_body_or_nothing() -> Result<ExitCode, Failed> {
    let stored = Stored::of()?;
    let row = [SESSION, "l1", AT, "lead", "the last line the lead wrote"]
        .map(|said| Stored::text(&Text::new(String::from(said))))
        .to_vec();
    let said = stored.read(LastSaid::from(Stored::session()?), vec![row])?;
    let none = stored.read(LastSaid::from(Stored::session()?), Vec::new())?;
    Passed::all([
        Passed::equal(&said, &Some(Stored::body(&Text::new(String::from("the last line the lead wrote")))?)),
        Passed::equal(&none, &None),
    ])
}

#[test]
fn a_day_s_calls_and_tool_uses_are_read_back_with_every_column_the_store_holds() -> Result<ExitCode, Failed> {
    let stored = Stored::of()?;
    let text = |said: &str| Stored::text(&Text::new(String::from(said)));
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
    Passed::all([
        Passed::equal(
            &spent.iter().map(shown).collect::<Vec<String>>(),
            &vec![
                format!(
                    "m1 {SESSION} {AT} claude-opus-5 Tokens(11) Tokens(22) Tokens(33) Tokens(44) Some(\"/w\") Some(\"o1\") Some(\"owner\") Some(Millis(5000))"
                ),
                format!("m2 {SESSION} {AT} claude-opus-5 Tokens(1) Tokens(2) Tokens(3) Tokens(4) None None None None"),
            ],
        ),
        Passed::equal(
            &used.iter().map(used_by).collect::<Vec<String>>(),
            &vec![String::from("m1 Bash Some(\"git worktree add\")"), String::from("m2 Read None")],
        ),
        Passed::equal(&Day::try_new(String::from("not a day")).is_err(), &true),
        Passed::equal(&Day::try_new(String::from("2026-13-41")).is_err(), &true),
        Passed::equal(day.inner(), &String::from("2026-12-11")),
        Passed::equal(&Millis::default(), &Millis::new(0)),
    ])
}

#[test]
fn the_pulls_and_details_the_store_holds_read_back_as_the_rows_they_were_written_from() -> Result<ExitCode, Failed> {
    let stored = Stored::of()?;
    let text = |said: &str| Stored::text(&Text::new(String::from(said)));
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
    Passed::all([
        Passed::equal(
            &read.iter().map(shown).collect::<Vec<String>>(),
            &vec![String::from("851 architecture/own-tests open"), String::from("850 architecture/own-crate merged")],
        ),
        Passed::equal(
            &detailed.iter().map(detailing).collect::<Vec<String>>(),
            &vec![String::from("851 architecture 10")],
        ),
    ])
}

#[test]
fn every_branching_the_store_holds_says_where_and_when_a_worktree_was_made() -> Result<ExitCode, Failed> {
    let stored = Stored::of()?;
    let text = |said: &str| Stored::text(&Text::new(String::from(said)));
    let row = vec![vec![text("/w"), text(AT), text("git worktree add --detach /w/wt-tests origin/main")]];
    let branchings = stored.read(Branchings, row)?;
    let shown = branchings
        .iter()
        .map(|branching| format!("{} {} {}", branching.place().inner(), branching.at(), branching.target()))
        .collect::<Vec<String>>();
    Passed::equal(&shown, &vec![format!("/w {AT} git worktree add --detach /w/wt-tests origin/main")])
}

#[test]
fn the_lines_and_steps_of_a_session_are_the_authors_the_kinds_and_the_rows_they_name() -> Result<ExitCode, Failed> {
    let read = Stored::transcript()?;
    let kept = SessionRecords::read(&Stored::session()?, &read, Reach::Workspace);
    let foreign = SessionRecords::read(&Stored::session()?, &read, Reach::Foreign);
    let authors: Vec<String> = kept.authors().map(|author| author.to_string()).collect();
    let kinds: Vec<String> = kept.unrecognised().iter().map(ToString::to_string).collect();
    Passed::all([
        Passed::equal(&authors, &vec![String::from("owner"), String::from("lead")]),
        Passed::equal(&kinds, &vec![String::from("brand-new-kind")]),
        Passed::equal(&foreign.authors().count(), &0),
        Passed::equal(&foreign.unrecognised().len(), &0),
        Passed::equal(&read.cursor().to_string(), &String::from("1034")),
    ])
}

#[test]
fn every_statement_this_crate_asks_the_store_for_is_the_sql_and_arguments_its_golden_says() -> Result<ExitCode, Failed>
{
    let stored = Stored::of()?;
    let read = Stored::transcript()?;
    let day = Day::try_new(String::from("2026-12-11"))?;
    let worked = Worked::new(
        vec![PullRow::new(PullId::new(851), Headed::new(String::from("architecture/own-tests")), Standing::Open)],
        vec![PullDetail::new(PullId::new(851), ProjectName::new(String::from("architecture")), DetailId::new(10))],
    );
    let overran = Overran::from(vec![
        Stored::body(&Text::new(String::from("one task")))?,
        Stored::body(&Text::new(String::from("another task")))?,
    ]);
    let asked = [
        stored.asked(SessionCursors),
        stored.asked(EndedTasks),
        stored.asked(Overruns),
        stored.asked(OwnerHistory),
        stored.asked(LastSaid::from(Stored::session()?)),
        stored.asked(DayCalls::from(Some(day.clone()))),
        stored.asked(DayCalls::from(None)),
        stored.asked(DayTools::from(Some(day))),
        stored.asked(Branchings),
        stored.asked(Pulls),
        stored.asked(PullDetails),
        stored.committed(SessionRecords::read(&Stored::session()?, &read, Reach::Workspace)),
        stored.committed(SessionRecords::read(&Stored::session()?, &read, Reach::Foreign)),
        stored.committed(worked),
        stored.committed(overran),
    ];
    let shown: String = asked.iter().map(Text::read).collect::<Vec<&str>>().join("\n");
    test_failure::golden!("tests/asked.txt").checked(shown)
}
