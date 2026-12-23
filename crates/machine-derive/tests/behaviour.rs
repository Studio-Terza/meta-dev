use std::collections::BTreeMap;

use dispatch_ports::Ran;
use file_ports::{Bytes, Location, Text};
use json_derive::Ours;
use json_ports::Json;
use machine::{
    Absent, Answered, Asked, Driven, Edge, Ended, File, Keyed, Patch, Played, Read, Refusal, Request, State, Tape,
};
use machine_derive::{Driven, Edge, Keyed, Patch, Request, State};
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use number_ports::Ordinal;
use test_failure::{Failed, Passed};
use timer_ports::{Elapsed, Wall};
use toml_derive::Configured;
use toml_ports::Configured;

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("worker.toml")]
struct Worker {
    start: Text,
    key: Named,
    file: Location,
    folder: Location,
    line: Text,
    said: Named,
    answered: Text,
    program: Text,
    arguments: Vec<Text>,
    turns: Turns,
    turned: Turns,
    written: Text,
}

#[derive(Newtype, Display, Deserialize, Serialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Named(Text);

#[derive(Newtype, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turns(Ordinal);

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

impl Opened {
    fn shut(self, _turned: Turned) -> Shut {
        Shut { turns: Turns(self.turns.0.next()) }
    }
}

impl From<&Opened> for Named {
    fn from(opened: &Opened) -> Named {
        Named(Text::told(&opened.turns.0))
    }
}

impl From<&Shut> for Named {
    fn from(shut: &Shut) -> Named {
        Named(Text::told(&shut.turns.0))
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

impl Worker {
    fn at(&self) -> Result<Wall, Failed> {
        Ok(self.start.as_ref().parse()?)
    }

    fn reading(&self) -> Reading {
        Reading { file: Read(File::new(self.file.clone())) }
    }

    fn played(&self, answers: &[Answered]) -> Result<Played<Result<Text, Refusal>>, Failed> {
        Ok(self.reading().driven(Tape::new(self.at()?, answers)))
    }
}

#[test]
fn a_derived_request_spells_the_call_it_runs_and_hears_what_the_answer_ran() -> Result<Passed, Failed> {
    let worker = Worker::configured()?;
    let at = worker.at()?;
    let echoed = Echoed { said: worker.said, directory: worker.folder };
    let words = match echoed.asked(at) {
        Asked::Ran(calls) => {
            calls.first().map(|call| call.made(|program, arguments, _fed| (program.clone(), arguments.to_vec())))
        }
        _unran => None,
    };
    let succeeded = Ran::Succeeded(worker.answered);
    let ran = Answered::Ran(Elapsed::default(), vec![Ok(succeeded.clone())]);
    Passed::all([
        Passed::equal(&words, &Some((worker.program, worker.arguments))),
        Passed::equal(&echoed.heard(&ran, at), &Some(succeeded)),
    ])
}

#[test]
fn a_derived_state_asks_the_fields_it_marks_and_steps_by_the_function_it_names() -> Result<Passed, Failed> {
    let worker = Worker::configured()?;
    let line = Answered::Filed(Ok(Bytes::from(&worker.line)));
    let played = worker.played(&[line.clone(), line])?;
    let refused = worker.played(&[Answered::Filed(Err(Refusal::Missing))])?;
    let asked = worker.reading().asks().asked(worker.at()?);
    Passed::all([
        Passed::equal(&asked, &Asked::Read(File::new(worker.file))),
        Passed::equal(&played.ended, &Some(Ok(worker.line))),
        Passed::equal(&refused.ended, &Some(Err(Refusal::Missing))),
    ])
}

#[test]
fn a_derived_edge_takes_its_input_to_the_state_the_edge_names() -> Result<Passed, Failed> {
    let Worker { turns, turned, .. } = Worker::configured()?;
    let shut = Opened { turns }.take(Turned);
    Passed::all([Passed::equal(&shut, &Shut { turns: turned }), Passed::equal(&shut.take(Cleared), &Absent)])
}

#[test]
fn a_derived_keyed_collection_holds_each_state_under_its_key_and_lists_what_it_holds() -> Result<Passed, Failed> {
    let Worker { key, turns, turned, .. } = Worker::configured()?;
    let mut opening = Opening::default();
    let placed = <Opening as Keyed<Opened, Named>>::placed(&mut opening, key.clone(), Opened { turns });
    let stepped = <Opening as Keyed<Opened, Named>>::apply(&mut opening, key.clone(), Turned);
    let shut = <Opening as Keyed<Shut, Named>>::taken(&mut opening, &key);
    Passed::all([
        Passed::equal(&placed, &key),
        Passed::equal(&stepped, &Some(key)),
        Passed::equal(&shut, &Some(Shut { turns: turned })),
    ])
}

#[test]
fn a_derived_keyed_collection_reads_back_from_the_list_it_writes() -> Result<Passed, Failed> {
    let Worker { turns, written: expected, .. } = Worker::configured()?;
    let shut = Shut { turns };
    let mut opening = Opening::default();
    let _placed = <Opening as Keyed<Shut, Named>>::placed(&mut opening, Named::from(&shut), shut);
    let written = Json::Compact.written(&opening)?;
    Passed::all([Passed::equal(&written, &expected), Passed::equal(&Json::read::<Opening>(&written)?, &opening)])
}

#[test]
fn a_derived_patch_says_what_changed_and_acts_that_change_on_the_collection() -> Result<Passed, Failed> {
    let Worker { key, turns, .. } = Worker::configured()?;
    let mut after = Opening::default();
    let _placed = <Opening as Keyed<Opened, Named>>::placed(&mut after, key, Opened { turns });
    let before = Opening::default();
    let patch = Patch::between(&before, &after);
    let unchanged = Patch::between(&after, &after);
    Passed::all([Passed::equal(&before.acted(patch), &after), Passed::equal(&after.clone().acted(unchanged), &after)])
}
