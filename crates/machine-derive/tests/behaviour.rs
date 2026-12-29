use std::cell::RefCell;
use std::collections::BTreeMap;
use std::slice::Iter;

use dispatch_ports::{Printed, Ran};
use file_ports::{Bytes, Location, Text};
use json_derive::Ours;
use json_ports::Json;
use machine::{
    Absent, Answered, Answerer, Asked, Driven, Edge, Ended, Exhausted, Keyed, Patch, Played, Read, Refusal, Request,
    State, Tape,
};
use machine_derive::{Asking, Edge, Keyed, Next, Patch, Request};
use newtype::{Newtype, Wrapping};
use newtype_derive::{Deserialize, Newtype, Serialize};
use timer_ports::{Elapsed, Wall};

#[derive(Newtype, Serialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Named(String);

#[derive(Newtype, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turns(u8);

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "echo", words("said", said.inner()), timeout = 30, answer = ran)]
struct Echoed {
    said: Named,
    directory: Location,
}

#[derive(Edge, Ours, Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[edge(on = Turned, to = Shut, by = Opened::shut)]
struct Opened {
    turns: Turns,
}

#[derive(Edge, Ours, Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[edge(on = Cleared, to = Absent, by = Absent::closed)]
struct Shut {
    turns: Turns,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Turned;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cleared;

#[derive(Keyed, Patch, Ours, Clone, Debug, Default, PartialEq, Eq)]
#[keyed(list = "held")]
struct Opening {
    #[keyed(tag = "opened")]
    opened: BTreeMap<Named, Opened>,
    #[keyed(tag = "shut")]
    shut: BTreeMap<Named, Shut>,
}

#[derive(Asking, Debug)]
struct Reading {
    #[asks]
    file: Read,
}

#[derive(Next, Debug)]
enum Stepped {
    Read(Boxed),
    Ended(Ended<Result<Text, Refusal>>),
}

#[derive(Asking, Debug)]
struct Boxed {
    held: Result<Text, Refusal>,
    #[asks]
    file: Read,
}

#[derive(Asking, Debug)]
struct Paired {
    #[asks]
    first: Read,
    #[asks]
    second: Option<Read>,
}

#[derive(Debug)]
struct Recorder<'answers>(RefCell<Iter<'answers, Vec<Answered>>>);

#[derive(Debug)]
struct Said;

impl Opened {
    fn shut(self, _turned: Turned) -> Shut {
        Shut { turns: Turns::new(self.turns.inner().saturating_add(1)) }
    }
}

impl From<&Opened> for Named {
    fn from(_opened: &Opened) -> Named {
        Named::new(String::from("a worker"))
    }
}

impl From<&Shut> for Named {
    fn from(_shut: &Shut) -> Named {
        Named::new(String::from("a worker"))
    }
}

impl State for Reading {
    type Next = Stepped;

    fn next(self, held: Self::Answer) -> Stepped {
        match held {
            Ok(read) => Stepped::Read(Boxed { held: Ok(read), file: self.file }),
            Err(refused) => Stepped::Ended(Ended::new(Err(refused))),
        }
    }
}

impl State for Boxed {
    type Next = Ended<Result<Text, Refusal>>;

    fn next(self, _again: Self::Answer) -> Ended<Result<Text, Refusal>> {
        Ended::new(self.held)
    }
}

impl State for Paired {
    type Next = Ended<Vec<Result<Text, Refusal>>>;

    fn next(self, read: Self::Answer) -> Self::Next {
        let PairedAsks { first, second } = read;
        Ended::new([first].into_iter().chain(second).collect())
    }
}

impl Answerer for Recorder<'_> {
    fn answered(&self, _asked: &[Asked], _now: Wall) -> Result<Vec<Answered>, Exhausted> {
        self.0.borrow_mut().next().cloned().ok_or(Exhausted)
    }
}

impl Said {
    const START: &'static str = "2026-12-12T00:00:00Z";

    fn at() -> Option<Wall> {
        Wall::read(Said::START)
    }

    fn read(text: &Text) -> Answered {
        Answered::Filed(Bytes::from(text.read()))
    }

    fn reading() -> Reading {
        Reading { file: Said::file("/w/a.txt") }
    }

    fn file(path: impl Into<Location>) -> Read {
        Read::new(path.into())
    }

    fn echoed() -> Echoed {
        Echoed { said: Named::new(String::from("hello")), directory: Location::from("/w") }
    }

    fn ran() -> Answered {
        Answered::Ran(Elapsed::default(), vec![Ok(Ran::Succeeded(Printed::new(String::from("said hello"))))])
    }

    fn played<S: Driven>(state: S, answers: &[Vec<Answered>]) -> Option<Played<S::Ended>> {
        Some(state.driven(Tape::new(Said::at()?, &Recorder(RefCell::new(answers.iter())))))
    }
}

#[test]
fn a_derived_request_spells_the_call_it_runs_and_hears_what_the_answer_ran() {
    let asked = Said::at().map(|now| Said::echoed().asked(now));
    let words = match asked.as_deref() {
        Some([Asked::Ran(calls)]) => calls.first().map(|call| {
            let command = call.command();
            let words = [command.get_program()].into_iter().chain(command.get_args());
            words.map(|word| word.to_string_lossy().into_owned()).collect::<Vec<String>>()
        }),
        _unran => None,
    };
    let heard = Said::at().map(|now| Said::echoed().heard(&[Said::ran()], now));
    assert_eq!(words, Some(["echo", "said", "hello"].map(String::from).to_vec()));
    assert_eq!(heard, Some(Some(Ran::Succeeded(Printed::new(String::from("said hello"))))));
}

#[test]
fn a_derived_asking_asks_the_fields_it_marks_and_the_state_steps_on_what_they_answer() {
    let asked = Said::at().map(|now| Said::reading().asked(now));
    let line = Text::new(String::from("a line"));
    let played = Said::played(Said::reading(), &[vec![Said::read(&line)], vec![Said::read(&line)]]);
    let refused = Said::played(Said::reading(), &[vec![Answered::Refused(Refusal::Missing)]]);
    assert_eq!(asked, Some(vec![Asked::Read(Location::from("/w/a.txt"))]));
    assert_eq!(played, Some(Played::Out(Ok(line))));
    assert_eq!(refused, Some(Played::Out(Err(Refusal::Missing))));
}

#[test]
fn a_state_that_asks_two_things_at_once_hears_each_answer_under_the_name_it_asked_by() {
    let paired = |second| Paired { first: Said::file("/w/a.txt"), second };
    let [one, two] = ["one", "two"].map(|said| Text::new(String::from(said)));
    let both = Said::played(paired(Some(Said::file("/w/b.txt"))), &[vec![Said::read(&one), Said::read(&two)]]);
    let alone = Said::played(paired(None), &[vec![Said::read(&one)]]);
    assert_eq!(both, Some(Played::Out(vec![Ok(one.clone()), Ok(two)])));
    assert_eq!(alone, Some(Played::Out(vec![Ok(one)])));
}

#[test]
fn a_derived_edge_takes_its_input_to_the_state_the_edge_names() {
    let opened = Opened { turns: Turns::new(2) };
    let shut = opened.take(Turned);
    assert_eq!(shut, Shut { turns: Turns::new(3) });
    assert_eq!(shut.take(Cleared), Absent);
}

#[test]
fn a_derived_keyed_collection_holds_each_state_under_its_key_and_lists_what_it_holds() {
    let key = Named::new(String::from("a worker"));
    let placed = Opening::default().placed(key.clone(), Opened { turns: Turns::new(2) });
    let opened =
        Opening { opened: BTreeMap::from([(key.clone(), Opened { turns: Turns::new(2) })]), ..Opening::default() };
    let stepped = Keyed::<Opened, Named>::moved(placed.clone(), key.clone(), Turned);
    let shut = Opening { shut: BTreeMap::from([(key.clone(), Shut { turns: Turns::new(3) })]), ..Opening::default() };
    let again = Keyed::<Opened, Named>::moved(shut.clone(), key.clone(), Turned);
    let closed = Keyed::<Shut, Named>::moved(shut.clone(), key, Cleared);
    assert_eq!(placed, opened);
    assert_eq!(stepped, shut);
    assert_eq!(again, shut);
    assert_eq!(closed, Opening::default());
}

#[test]
fn a_derived_keyed_collection_reads_back_from_the_list_it_writes() {
    let key = Named::new(String::from("a worker"));
    let opening = Opening::default().placed(key, Shut { turns: Turns::new(4) });
    let written = Json::Compact.written(&opening).map_err(|unwritten| unwritten.to_string());
    let read = written.as_deref().map(|text| Json::read::<Opening>(text).map_err(|unread| unread.to_string()));
    assert_eq!(written.as_deref(), Ok(r#"{"held":[{"shut":{"turns":4}}]}"#));
    assert_eq!(read, Ok(Ok(opening)));
}

#[test]
fn a_derived_patch_says_what_changed_and_acts_that_change_on_the_collection() {
    let key = Named::new(String::from("a worker"));
    let after = Opening::default().placed(key, Opened { turns: Turns::new(1) });
    let before = Opening::default();
    let patch = Patch::between(&before, &after);
    let unchanged = Patch::between(&after, &after);
    assert_eq!(before.acted(patch), after);
    assert_eq!(after.clone().acted(unchanged), after);
}
