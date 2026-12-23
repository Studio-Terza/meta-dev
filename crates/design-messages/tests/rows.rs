use design_messages::{
    Branchings, CallSpent, Cursors, Day, DayCalls, DayTools, DetailId, EndedTasks, Headed, LastSaid, Millis, Overran,
    Overruns, OwnerHistory, ProjectName, PullDetail, PullDetails, PullId, PullRow, Pulls, Reach, Said, SessionCursors,
    SessionRecords, Standing, ToolSpent, Worked,
};
use failure_derive::Embedded;
use file_ports::{Bytes, Joint, Location, Text};
use json_ports::Json;
use machine::{Answered, Asked, Commit, Fetch, Refusal, Request, Statement};
use number_ports::{Count, Ordinal};
use store_ports::{Query, Value};
use test_failure::{Embedded, Failed, Passed};
use timer_ports::{Elapsed, Wall};
use toml_derive::Configured;
use toml_ports::Configured;
use transcript_ports::{Body, Cursor, Read, SessionId, Uuid};

#[derive(Embedded)]
#[embedded("said.jsonl", "calls.jsonl", "tools.jsonl", "written.jsonl")]
struct Fixtures;

#[derive(strum::Display, Clone, Copy, Debug)]
enum Kept {
    #[strum(to_string = "said.jsonl")]
    Said,
    #[strum(to_string = "calls.jsonl")]
    Calls,
    #[strum(to_string = "tools.jsonl")]
    Tools,
    #[strum(to_string = "written.jsonl")]
    Written,
}

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("rows.toml")]
struct Cases {
    session: SessionId,
    cursors: Resumed,
    ended: Shown,
    overran: Shown,
    history: Shown,
    quoted: Vec<Quoted>,
    answered: Vec<Quoted>,
    last: Last,
    day: Daily,
    span: Vec<Span>,
    pulls: Shown,
    details: Shown,
    branchings: Shown,
    records: Recorded,
    worked: Working,
}

#[derive(Debug, serde::Deserialize)]
struct Shown {
    rows: Vec<Vec<Value>>,
    shown: Vec<Text>,
}

#[derive(Debug, serde::Deserialize)]
struct Resumed {
    elsewhere: SessionId,
    read: Shown,
}

#[derive(Debug, serde::Deserialize)]
struct Quoted {
    name: Text,
    #[serde(default)]
    rows: Vec<Vec<Value>>,
    uuid: Uuid,
    excerpt: Body,
    #[serde(default)]
    cited: Vec<Text>,
}

#[derive(Debug, serde::Deserialize)]
struct Last {
    asked: Vec<Vec<Value>>,
    read: Shown,
}

#[derive(Debug, serde::Deserialize)]
struct Daily {
    day: Text,
    asked: Vec<Vec<Value>>,
    undated: Vec<Text>,
    elapsed: Count,
    calls: Vec<Text>,
    tools: Vec<Text>,
}

#[derive(Debug, serde::Deserialize)]
struct Span {
    spent: Count,
    before: Vec<Count>,
    after: Count,
}

#[derive(Debug, serde::Deserialize)]
struct Recorded {
    authors: Vec<Text>,
    kinds: Vec<Text>,
    reached: Text,
}

#[derive(Debug, serde::Deserialize)]
struct Working {
    pull: Ordinal,
    branch: Text,
    project: Text,
    detail: DetailId,
    written: Vec<Vec<Value>>,
}

#[derive(derive_more::Display, Debug)]
#[display("{_0:?}")]
struct Spoken<'held>(&'held Statement);

#[derive(derive_more::Display, Debug)]
#[display("arguments: {_0:?} }}")]
struct Arguments<'held>(&'held [Value]);

struct Store;

impl Store {
    fn read<Asking: Query + Clone>(query: Asking, rows: &[Vec<Value>]) -> Result<Asking::Rows, Refusal> {
        Fetch(query).heard(&Answered::Rows(Ok(rows.to_vec())), Wall::unix(Elapsed::default()))
    }

    fn asked<Asking: Query + Clone>(query: Asking) -> Vec<Statement> {
        match Fetch(query).asked(Wall::unix(Elapsed::default())) {
            Asked::Fetched(statement) => vec![statement],
            _unfetched => Vec::new(),
        }
    }

    fn holds(statements: &[Statement], rows: &[Vec<Value>]) -> Result<Passed, Failed> {
        let missing = statements.iter().zip(rows).filter(|(statement, row)| {
            let arguments = Text::told(&Arguments(row));
            !Text::told(&Spoken(statement)).as_ref().contains(arguments.as_ref())
        });
        Passed::all([
            Passed::equal(&missing.collect(), &Vec::new()),
            Passed::equal(&Count::of(statements), &Count::of(rows)),
        ])
    }
}

impl From<Kept> for Location {
    fn from(kept: Kept) -> Location {
        Location::from(&Text::told(&kept))
    }
}

impl Fixtures {
    fn text(kept: Kept) -> Result<Text, Failed> {
        let at = Location::from(kept);
        let held = Fixtures::tree().held().find(|held| held.path == at);
        Ok(held.map(|found| found.text).ok_or(at)?)
    }

    fn rows(kept: Kept) -> Result<Vec<Vec<Value>>, Failed> {
        Ok(Json::every(&Fixtures::text(kept)?).collect::<Result<_, _>>()?)
    }
}

impl Shown {
    fn read<Asking: Query<Rows = Vec<Row>> + Clone, Row>(
        &self,
        query: Asking,
        shown: impl Fn(&Row) -> Text,
    ) -> Result<Passed, Failed> {
        let read = Store::read(query, &self.rows)?;
        Passed::equal(&read.iter().map(shown).collect::<Vec<Text>>(), &self.shown)
    }
}

impl Quoted {
    fn checked(&self, history: &[Said]) -> Result<Passed, Failed> {
        let quotes = history.iter().filter_map(|said| said.quoted(&self.uuid, &self.excerpt));
        let cited: Vec<Text> = quotes.map(|quote| quote.cited()).collect();
        Passed::equal(&(&self.name, &cited), &(&self.name, &self.cited))
    }
}

#[test]
fn the_cursors_the_store_holds_say_where_each_session_was_read_to() -> Result<Passed, Failed> {
    let Cases { session, cursors: Resumed { elsewhere, read: Shown { rows, shown } }, .. } = Cases::configured()?;
    let read = Store::read(SessionCursors, &rows)?;
    let none = Store::read(SessionCursors, &[])?;
    Passed::all([
        Passed::equal(&vec![Text::told(&read.resuming(&session))], &shown),
        Passed::equal(&read.resuming(&elsewhere), &Cursor::default()),
        Passed::equal(&none.resuming(&session), &Cursor::default()),
        Passed::equal(&Cursors::default().resuming(&session), &Cursor::default()),
    ])
}

#[test]
fn every_row_the_store_holds_reads_back_as_what_it_was_written_from() -> Result<Passed, Failed> {
    let Cases { ended, overran, history, pulls, details, branchings, .. } = Cases::configured()?;
    let said = |said: &Said| {
        said.made(|uuid, at, body| Joint::Words.joining([Text::told(uuid), Text::told(at), Text::told(body)]))
    };
    Passed::all([
        ended.read(EndedTasks, Text::told),
        overran.read(Overruns, Text::told),
        history.read(OwnerHistory, said),
        pulls.read(Pulls, |pull| {
            pull.made(|number, branch, state| {
                Joint::Words.joining([Text::told(&number), Text::told(branch), Text::told(&state)])
            })
        }),
        details.read(PullDetails, |detail| {
            detail.made(|pull, project, number| {
                Joint::Words.joining([Text::told(&pull), Text::told(project), Text::told(&number)])
            })
        }),
        branchings.read(Branchings, |branching| {
            branching
                .made(|place, at, target| Joint::Words.joining([Text::told(place), Text::told(at), Text::told(target)]))
        }),
    ])
}

#[test]
fn a_quote_cites_only_the_message_it_is_in_and_the_question_that_message_answered() -> Result<Passed, Failed> {
    let Cases { history, quoted, answered, .. } = Cases::configured()?;
    let said = Store::read(OwnerHistory, &history.rows)?;
    let within = quoted.iter().map(|quote| quote.checked(&said));
    let alone = answered.iter().map(|quote| quote.checked(&Store::read(OwnerHistory, &quote.rows)?));
    Passed::all(within.chain(alone))
}

#[test]
fn the_last_thing_the_lead_said_in_a_session_is_its_body_or_nothing() -> Result<Passed, Failed> {
    let Cases { session, last: Last { asked, read }, .. } = Cases::configured()?;
    let last = LastSaid::from(session);
    let said = Store::read(last.clone(), &read.rows)?;
    let none = Store::read(last.clone(), &[])?;
    Passed::all([
        Passed::equal(&said.iter().map(Text::told).collect(), &read.shown),
        Passed::equal(&none, &None),
        Store::holds(&Store::asked(last), &asked),
    ])
}

#[test]
fn a_day_s_calls_and_tool_uses_are_read_back_with_every_column_the_store_holds() -> Result<Passed, Failed> {
    let Cases { day: Daily { day, asked, undated, elapsed, calls, tools }, .. } = Cases::configured()?;
    let dated = Day::try_new(day.clone())?;
    let [spent, undated_calls] = [DayCalls::from(Some(dated.clone())), DayCalls::from(None)];
    let called = Store::read(spent.clone(), &Fixtures::rows(Kept::Calls)?)?;
    let ran = Store::read(DayTools::from(None), &Fixtures::rows(Kept::Tools)?)?;
    let call_shown = |call: &CallSpent| {
        let named = call.made(|message, session, at, model| {
            [Text::told(message), Text::told(session), Text::told(at), Text::told(model)]
        });
        let tokens =
            call.spending(|fresh, written, read, output| [fresh, written, read, output].map(|held| Text::told(&held)));
        let placed = call.placed(|place, opening, trigger, _elapsed| {
            [place.map(Text::told), opening.map(Text::told), trigger.map(|held| Text::told(&held))]
        });
        Joint::Words.joining(named.into_iter().chain(tokens).chain(placed.into_iter().flatten()))
    };
    let tool_shown = |tool: &ToolSpent| {
        tool.made(|message, name, target| {
            Joint::Words.joining(
                [Some(Text::told(message)), Some(Text::told(name)), target.map(Text::told)].into_iter().flatten(),
            )
        })
    };
    let lasted: Vec<Option<Millis>> =
        called.iter().map(|call| call.placed(|_place, _opening, _trigger, held| held)).collect();
    let refused = undated.into_iter().filter_map(|text| Day::try_new(text).into_iter().next());
    Passed::all([
        Passed::equal(&called.iter().map(call_shown).collect(), &calls),
        Passed::equal(&ran.iter().map(tool_shown).collect(), &tools),
        Passed::equal(&lasted, &vec![Some(Millis::new(elapsed)), None]),
        Store::holds(&Store::asked(spent), &asked),
        Store::holds(&Store::asked(DayTools::from(Some(dated.clone()))), &asked),
        Store::holds(&Store::asked(undated_calls), &[vec![Value::Null]]),
        Store::holds(&Store::asked(DayTools::from(None)), &[vec![Value::Null]]),
        Passed::equal(&refused.collect(), &Vec::<Day>::new()),
        Passed::equal(&Text::told(&dated), &day),
    ])
}

#[test]
fn a_span_after_earlier_spans_is_what_it_adds_beyond_the_latest_of_them_and_is_never_negative() -> Result<Passed, Failed>
{
    let Cases { span, .. } = Cases::configured()?;
    Passed::all(span.into_iter().map(|Span { spent, before, after }| {
        let earlier: Vec<Millis> = before.into_iter().map(Millis::new).collect();
        Passed::equal(&Millis::new(spent).after(&earlier), &Millis::new(after))
    }))
}

#[test]
fn a_session_s_records_are_the_rows_its_lines_and_steps_name_and_a_foreign_one_keeps_only_its_ledger()
-> Result<Passed, Failed> {
    let Cases { session, records: Recorded { authors, kinds, reached }, .. } = Cases::configured()?;
    let read = Read::complete(&Bytes::from(&Fixtures::text(Kept::Said)?), Cursor::default());
    let kept = SessionRecords::read(&session, &read, Reach::Workspace);
    let foreign = SessionRecords::read(&session, &read, Reach::Foreign);
    let checks = Passed::all([
        Passed::equal(&kept.authors().map(|author| Text::told(&author)).collect(), &authors),
        Passed::equal(&kept.unrecognised().iter().map(Text::told).collect(), &kinds),
        Passed::equal(&foreign.authors().collect(), &Vec::new()),
        Passed::equal(foreign.unrecognised(), &[]),
        Passed::equal(&read.reached(|cursor| Text::told(&cursor)), &reached),
    ]);
    let [whole, ledger] = [Commit::of(kept), Commit::of(foreign)];
    let rest = match whole.statements() {
        [_owner, _lead, _ended, rest @ ..] => Some(rest),
        [..] => None,
    };
    Passed::all([
        checks,
        Store::holds(whole.statements(), &Fixtures::rows(Kept::Written)?),
        Passed::equal(&rest, &Some(ledger.statements())),
    ])
}

#[test]
fn a_pull_an_overrun_and_a_detail_are_written_with_the_arguments_their_rows_hold() -> Result<Passed, Failed> {
    let Cases { overran, worked: Working { pull, branch, project, detail, written }, .. } = Cases::configured()?;
    let numbered = PullId::new(pull);
    let worked = Worked::new(
        vec![PullRow::new(numbered, Headed::new(branch), Standing::Open)],
        vec![PullDetail::new(numbered, ProjectName::new(project), detail)],
    );
    let tasks = Store::read(Overruns, &overran.rows)?;
    Passed::all([
        Store::holds(Commit::of(worked).statements(), &written),
        Store::holds(Commit::of(Overran::from(tasks)).statements(), &overran.rows),
    ])
}
