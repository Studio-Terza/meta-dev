use grammar::shell::Word;
use machine::Edge;

use crate::refusal::Refusal;
use crate::ruled::Ruled;
use crate::scratch::Scratch;
use crate::spelled::{Asking, Finding, Program, Setting, Streaming};

#[derive(Debug)]
pub(crate) struct Commands(Vec<Run>);

#[derive(Debug)]
struct Run {
    words: Vec<Word>,
    targets: Targets,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Targets {
    Typed,
    Found,
}

impl FromIterator<Vec<Word>> for Commands {
    fn from_iter<Read: IntoIterator<Item = Vec<Word>>>(read: Read) -> Commands {
        let typed = read.into_iter().map(|words| Run { words, targets: Targets::Typed });
        Commands(typed.flat_map(Run::unwrapped).collect())
    }
}

impl Edge<&Scratch> for Commands {
    type Next = Ruled;

    fn take(self, scratch: &Scratch) -> Ruled {
        self.0.iter().find_map(|run| run.refused(scratch)).map_or(Ruled::Allowed, Ruled::Refused)
    }
}

impl Run {
    fn unwrapped(self) -> Vec<Run> {
        let arguments = self.words.get(1..).unwrap_or_default();
        let after = |start: usize| arguments.get(start..).unwrap_or_default().to_vec();
        let first = || arguments.iter().position(|word| word.read::<Setting>().is_none()).map(after);
        let inner: Vec<Run> = match self.program() {
            Some(Program::Wraps) => first().map(|words| Run { words, ..self }).into_iter().collect(),
            Some(Program::Feeds) => first().map(|words| Run { words, targets: Targets::Found }).into_iter().collect(),
            Some(Program::Finds) => {
                let runs = arguments.iter().enumerate().filter(|(_, word)| word.read() == Some(Finding::Runs));
                runs.map(|(at, _)| Run { words: after(at + 1), targets: Targets::Found }).collect()
            }
            Some(
                Program::Deletes
                | Program::Interprets
                | Program::Converses
                | Program::Streams
                | Program::Writes
                | Program::Asks,
            )
            | None => Vec::new(),
        };
        [self].into_iter().chain(inner.into_iter().flat_map(Run::unwrapped)).collect()
    }

    fn program(&self) -> Option<Program> {
        self.words.first().filter(|word| word.written().is_none())?.read()
    }

    fn refused(&self, scratch: &Scratch) -> Option<Refusal> {
        let (head, arguments) = self.words.split_first()?;
        let ruled = match self.program() {
            Some(Program::Deletes) => {
                let typed = self.targets == Targets::Typed && arguments.iter().all(|word| word.literal().is_some());
                (!typed).then(|| Refusal::Unlisted(head.clone()))
            }
            Some(Program::Finds) => {
                let deletes = arguments.iter().any(|word| word.read() == Some(Finding::Deletes));
                deletes.then(|| Refusal::Unlisted(head.clone()))
            }
            Some(Program::Interprets) => Some(Refusal::Interpreted(head.clone())),
            Some(Program::Converses) => Some(Refusal::Untimed(head.clone())),
            Some(Program::Streams) => {
                let edits = arguments.iter().any(|word| word.read() == Some(Streaming::InPlace));
                edits.then(|| Refusal::Edited(head.clone()))
            }
            Some(Program::Writes) => {
                let named = |word: &&Word| word.read() != Some(Setting::Flag);
                arguments.iter().filter(named).find_map(|word| scratch.outside(word))
            }
            Some(Program::Asks) => {
                let merges = arguments
                    .iter()
                    .zip(arguments.iter().skip(1))
                    .any(|(asked, act)| asked.read() == Some(Asking::Pull) && act.read() == Some(Asking::Merge));
                merges.then_some(Refusal::Merged)
            }
            Some(Program::Feeds | Program::Wraps) | None => None,
        };
        ruled.or_else(|| self.words.iter().filter_map(Word::written).find_map(|word| scratch.outside(word)))
    }
}
