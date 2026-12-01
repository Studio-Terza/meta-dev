mod ignored;

use std::io::Write;
use std::path::PathBuf;

use console_ports::Argument;
use file_ports::Files;
use invariants::Ignoring;
use newtype::Newtype;
use syntax::{Judged, Shown};

use ignored::Ignored;
pub use syntax::Verdict;

#[derive(Debug)]
pub struct Lint {
    roots: Vec<Root>,
    shown: Shown,
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Root(PathBuf);

impl Lint {
    const LINT: &'static str = "lint";
    const TIMINGS: &'static str = "--timings";
    const CURRENT: &'static str = ".";

    #[must_use]
    pub fn asked(arguments: &[Argument]) -> Option<Lint> {
        match arguments {
            [first, rest @ ..] if first == Lint::LINT => Some(Lint::from_args(rest)),
            [..] => None,
        }
    }

    #[must_use]
    pub fn from_args(given: &[Argument]) -> Lint {
        let shown = given.iter().find(|argument| *argument == Lint::TIMINGS).map_or(Shown::Gate, |_| Shown::Timings);
        let named: Vec<Root> =
            given.iter().filter(|argument| *argument != Lint::TIMINGS).map(|argument| Root(argument.path())).collect();
        let roots = match named.first() {
            Some(_) => named,
            None => vec![Root(PathBuf::from(Lint::CURRENT))],
        };
        Lint { roots, shown }
    }

    pub fn verdict(
        &self,
        files: &(impl Files + Sync),
        working: &Root,
        out: &mut impl Write,
        err: &mut impl Write,
    ) -> Verdict {
        let roots: Vec<PathBuf> = self.roots.iter().map(|root| root.0.clone()).collect();
        match Judged::read(files, &working.0, &roots).written(self.shown, out, err) {
            Ok(verdict) => verdict,
            Err(failure) => {
                writeln!(err, "cannot write the output: {failure}").ignoring(Ignored::Unwritable);
                Verdict::Refused
            }
        }
    }
}
