use std::collections::BTreeMap;

use dispatch_ports::{Printed, Ran};
use file_ports::{Bytes, Location, Text};
use json_derive::Ours;
use json_ports::Json;
use machine::{
    Absent, Answered, Asked, Driven, Edge, Ended, File, Keyed, Patch, Played, Read, Refusal, Request, State, Tape,
};
use machine_derive::{Driven, Edge, Keyed, Patch, Request, State};
use newtype::Wrapping;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use timer_ports::{Elapsed, Wall};

#[derive(Newtype, Display, Serialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Named(String);

#[derive(Newtype, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turns(u8);

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "echo", words("said", said), timeout = 30, answer = ran)]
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

#[derive(State, Debug)]
#[state(Next = Stepped, by = Reading::read)]
struct Reading {
    #[asks]
    file: Read,
}

#[derive(Driven, Debug)]
enum Stepped {
    Read(Boxed),
    Ended(Ended<Result<Text, Refusal>>),
}

#[derive(State, Debug)]
#[state(Next = Ended<Result<Text, Refusal>>, by = Boxed::ended)]
struct Boxed {
    held: Result<Text, Refusal>,
    #[asks]
    file: Read,
}

#[derive(Debug)]
struct Said;

impl Opened {
    fn shut(self, _turned: Turned) -> Shut {
        Shut { turns: Turns::new(self.turns.taken().saturating_add(1)) }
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

impl Reading {
    fn read(self, held: Result<Text, Refusal>) -> Stepped {
        match held {
            Ok(read) => Stepped::Read(Boxed { held: Ok(read), file: self.file }),
            Err(refused) => Stepped::Ended(Ended(Err(refused))),
        }
    }
}

impl Boxed {
    fn ended(self, _again: Result<Text, Refusal>) -> Ended<Result<Text, Refusal>> {
        Ended(self.held)
    }
}

impl Said {
    const START: &'static str = "2026-12-12T00:00:00Z";

    fn at() -> Option<Wall> {
        Wall::read(Said::START)
    }

    fn read(text: &Text) -> Answered {
        Answered::Filed(Ok(Bytes::from(text.read())))
    }

    fn reading() -> Reading {
        Reading { file: Read(File::new(Location::from("/w/a.txt"))) }
    }

    fn echoed() -> Echoed {
        Echoed { said: Named::new(String::from("hello")), directory: Location::from("/w") }
    }

    fn ran() -> Answered {
        Answered::Ran(Elapsed::default(), vec![Ok(Ran::Succeeded(Printed::new(String::from("said hello"))))])
    }

    fn played(answers: &[Answered]) -> Option<Played<Result<Text, Refusal>>> {
        Said::at().map(|now| Said::reading().driven(Tape::new(now, answers)))
    }
}

#[test]
fn a_derived_request_spells_the_call_it_runs_and_hears_what_the_answer_ran() {
    let asked = Said::at().map(|now| Said::echoed().asked(now));
    let words = match asked {
        Some(Asked::Ran(calls)) => {
            calls.first().map(|call| call.made(|program, arguments| (program.to_owned(), arguments.to_vec())))
        }
        _unran => None,
    };
    let heard = Said::at().map(|now| Said::echoed().heard(&Said::ran(), now));
    assert_eq!(words, Some((String::from("echo"), vec![String::from("said"), String::from("hello")])));
    assert_eq!(heard, Some(Some(Ran::Succeeded(Printed::new(String::from("said hello"))))));
}

#[test]
fn a_derived_state_asks_the_fields_it_marks_and_steps_by_the_function_it_names() {
    let asked = Said::at().map(|now| Said::reading().asks().asked(now));
    let line = Text::new(String::from("a line"));
    let played = Said::played(&[Said::read(&line), Said::read(&line)]);
    let refused = Said::played(&[Answered::Filed(Err(Refusal::Missing))]);
    assert_eq!(asked, Some(Asked::Read(File::new(Location::from("/w/a.txt")))));
    assert_eq!(played.and_then(|play| play.ended), Some(Ok(Text::new(String::from("a line")))));
    assert_eq!(refused.and_then(|play| play.ended), Some(Err(Refusal::Missing)));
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
    let mut opening = Opening::default();
    let placed = <Opening as Keyed<Opened, Named>>::placed(&mut opening, key.clone(), Opened { turns: Turns::new(2) });
    let stepped = <Opening as Keyed<Opened, Named>>::apply(&mut opening, key.clone(), Turned);
    let shut = <Opening as Keyed<Shut, Named>>::taken(&mut opening, &key);
    assert_eq!(placed, key);
    assert_eq!(stepped, Some(key));
    assert_eq!(shut, Some(Shut { turns: Turns::new(3) }));
}

#[test]
fn a_derived_keyed_collection_reads_back_from_the_list_it_writes() {
    let mut opening = Opening::default();
    let key = Named::new(String::from("a worker"));
    let _placed = <Opening as Keyed<Shut, Named>>::placed(&mut opening, key, Shut { turns: Turns::new(4) });
    let written = Json::Compact.written(&opening).map_err(|unwritten| unwritten.to_string());
    let read = written.as_deref().map(|text| Json::read::<Opening>(text).map_err(|unread| unread.to_string()));
    assert_eq!(written.as_deref(), Ok(r#"{"held":[{"shut":{"turns":4}}]}"#));
    assert_eq!(read, Ok(Ok(opening)));
}

#[test]
fn a_derived_patch_says_what_changed_and_acts_that_change_on_the_collection() {
    let key = Named::new(String::from("a worker"));
    let mut after = Opening::default();
    let _placed = <Opening as Keyed<Opened, Named>>::placed(&mut after, key, Opened { turns: Turns::new(1) });
    let before = Opening::default();
    let patch = Patch::between(&before, &after);
    let unchanged = Patch::between(&after, &after);
    assert_eq!(before.acted(patch), after);
    assert_eq!(after.clone().acted(unchanged), after);
}
