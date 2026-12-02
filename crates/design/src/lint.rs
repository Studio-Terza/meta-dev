mod ignored;

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use file_ports::Files;
use invariants::Ignoring;
use syntax::{Half, Judged, Shown};

use ignored::Ignored;
pub use syntax::Verdict;

#[derive(Debug)]
pub struct Lint {
    roots: Vec<PathBuf>,
    shown: Shown,
}

impl Lint {
    const LINT: &'static str = "lint";
    const TIMINGS: &'static str = "--timings";
    const SMELLS: &'static str = "--smells";
    const SEALED: &'static str = "--smells=test";
    const CURRENT: &'static str = ".";

    #[must_use]
    pub fn asked(arguments: &[OsString]) -> Option<Lint> {
        match arguments {
            [first, rest @ ..] if first == Lint::LINT => Some(Lint::from_args(rest.iter().cloned())),
            [..] => None,
        }
    }

    pub fn from_args(arguments: impl IntoIterator<Item = OsString>) -> Lint {
        let given: Vec<OsString> = arguments.into_iter().collect();
        let flag = |argument: &OsString| match argument.to_str() {
            Some(Lint::TIMINGS) => Some(Shown::Timings),
            Some(Lint::SMELLS) => Some(Shown::Smells(Half::Tune)),
            Some(Lint::SEALED) => Some(Shown::Smells(Half::Test)),
            Some(_) | None => None,
        };
        let shown = given.iter().find_map(flag).unwrap_or(Shown::Gate);
        let named: Vec<PathBuf> = given.iter().filter(|argument| flag(argument).is_none()).map(PathBuf::from).collect();
        let roots = match named.first() {
            Some(_) => named,
            None => vec![PathBuf::from(Lint::CURRENT)],
        };
        Lint { roots, shown }
    }

    pub fn verdict(
        &self,
        files: &(impl Files + Sync),
        working: &Path,
        out: &mut impl Write,
        err: &mut impl Write,
    ) -> Verdict {
        match Judged::read(files, working, &self.roots, self.shown).written(self.shown, out, err) {
            Ok(verdict) => verdict,
            Err(failure) => {
                writeln!(err, "cannot write the output: {failure}").ignoring(Ignored::Unwritable);
                Verdict::Refused
            }
        }
    }
}
