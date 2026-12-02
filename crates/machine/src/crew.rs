use std::iter;

use console_ports::Console;
use dispatch_ports::{DispatchFailure, Shell};
use file_ports::{Bytes, FileFailure, Files, Text};
use invariants::Ignoring;
use newtype::Wrapping;
use pipeline::Measure;
use timer_ports::{Clock, Elapsed, Wall};

use crate::asked::{Answered, Asked, Refusal};
use crate::ignored::Ignored;
use crate::state::{Played, Tape};

#[derive(Debug)]
pub struct Crew<'ports, C: Clock, G: Shell, T: Console, F: Files> {
    clock: &'ports C,
    shell: &'ports G,
    console: &'ports T,
    files: &'ports F,
}

#[derive(Debug)]
struct Replay<E> {
    played: Played<E>,
    answers: Vec<Answered>,
}

impl<'ports, C: Clock, G: Shell, T: Console, F: Files> Crew<'ports, C, G, T, F> {
    pub fn new(clock: &'ports C, shell: &'ports G, console: &'ports T, files: &'ports F) -> Crew<'ports, C, G, T, F> {
        Crew { clock, shell, console, files }
    }

    pub fn played<E>(&self, run: impl Fn(Tape<'_>) -> Played<E>) -> Played<E> {
        let start = self.clock.now();
        let first = Replay { played: run(Tape::new(start, &[])), answers: Vec::new() };
        let rounds = iter::successors(Some(first), |replay| {
            let pending = replay.played.asked.get(replay.answers.len());
            pending.map(|asked| {
                let answered = self.performed(start, &replay.answers, asked);
                let answers = [replay.answers.clone(), vec![answered]].concat();
                Replay { played: run(Tape::new(start, &answers)), answers }
            })
        });
        rounds.last().map_or_else(|| Played { asked: Vec::new(), ended: None }, |replay| replay.played)
    }

    fn performed(&self, start: Wall, heard: &[Answered], asked: &Asked) -> Answered {
        let before = start.after(Elapsed::total(heard.iter().map(Answered::took)));
        let filed = |filed: Result<Text, FileFailure>| {
            let refused = filed.map_err(Refusal::said);
            Answered::new(self.clock.now().since(before), Vec::new(), Some(refused))
        };
        match asked {
            Asked::Ran(calls) => {
                let finished = self.shell.fanned(calls).into_iter().map(|ran| ran.map_err(Crew::<C, G, T, F>::refused));
                Answered::new(self.clock.now().since(before), finished.collect(), None)
            }
            Asked::Paused(pause) => Answered::new(self.clock.paused(*pause).since(before), Vec::new(), None),
            Asked::Said(line) => {
                let _said = self.console.said(line.read()).ignoring(Ignored::Unsaid);
                Answered::new(self.clock.now().since(before), Vec::new(), None)
            }
            Asked::Read(file) => filed(self.files.read_text(file.inner())),
            Asked::Wrote(file, text) => {
                filed(self.files.write(file.inner(), Bytes::from(text.read())).map(|_filed| Text::default()))
            }
            Asked::Appended(file, text) => {
                filed(self.files.append(file.inner(), &Bytes::from(text.read())).map(|_filed| Text::default()))
            }
        }
    }

    fn refused(failure: DispatchFailure) -> Refusal {
        match failure {
            DispatchFailure::Spawn(source) => Refusal::said(source),
            DispatchFailure::Collect(_) | DispatchFailure::Unjoined | DispatchFailure::Kill(_) => {
                Refusal::said(failure)
            }
        }
    }
}
