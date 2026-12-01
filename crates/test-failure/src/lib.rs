use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Termination};
use std::sync::OnceLock;

use console_ports::Inherited;
use json_ports::Decode;
use toml_ports::Toml;

#[derive(Debug, PartialEq, Eq)]
pub struct Failed(String);

impl<Failure: fmt::Display> From<Failure> for Failed {
    fn from(failure: Failure) -> Failed {
        Failed(failure.to_string())
    }
}

#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
#[must_use]
pub struct Passed;

#[derive(Debug)]
pub struct Golden(PathBuf);

#[derive(Debug)]
pub struct Cases;

#[derive(Debug)]
struct Machine {
    recording: Option<OsString>,
    roots: Vec<PathBuf>,
}

impl Machine {
    const RECORD: &'static str = "RECORD_GOLDENS";
    const HOME: &'static str = "HOME";

    fn read() -> &'static Machine {
        static MACHINE: OnceLock<Machine> = OnceLock::new();
        MACHINE.get_or_init(|| {
            let home = Inherited.variable(OsStr::new(Machine::HOME)).map(PathBuf::from);
            let roots = home.into_iter().chain([Inherited.temporary()]).map(|root| root.components().collect());
            Machine {
                recording: Inherited.variable(OsStr::new(Machine::RECORD)),
                roots: roots.filter(|root: &PathBuf| root.parent().is_some()).collect(),
            }
        })
    }

    fn unleaked<'shown>(&self, named: &Path, shown: &'shown str) -> Result<&'shown str, Failed> {
        let leaked = self.roots.iter().find(|root| shown.contains(root.to_string_lossy().as_ref()));
        leaked.map_or(Ok(shown), |root| {
            Err(Failed(format!(
                "{} shows {}, a directory of the machine running the test; show paths relative to the test's own root",
                named.display(),
                root.display()
            )))
        })
    }
}

impl Golden {
    #[must_use]
    pub fn at(manifest: &Path, relative: &str) -> Golden {
        Golden(manifest.join(relative))
    }

    pub fn checked(&self, shown: &str) -> Result<Passed, Failed> {
        let machine = Machine::read();
        let vetted = machine.unleaked(&self.0, shown)?;
        machine.recording.as_ref().map_or(Ok(()), |_| fs::write(&self.0, vetted))?;
        let golden = fs::read_to_string(&self.0)?;
        (golden == vetted).then_some(Passed).ok_or_else(|| {
            Failed(format!(
                "{} differs from what was shown; rerun with {}=1 to record it:\n{shown}",
                self.0.display(),
                Machine::RECORD
            ))
        })
    }
}

impl Cases {
    pub fn read<Read: Decode>(path: &Path) -> Result<Read, Failed> {
        let text = fs::read_to_string(path)?;
        Ok(Toml::read(Machine::read().unleaked(path, &text)?)?)
    }
}

impl Passed {
    pub fn equal<Value: PartialEq + fmt::Debug + ?Sized>(actual: &Value, expected: &Value) -> Result<Passed, Failed> {
        (actual == expected).then_some(Passed).ok_or_else(|| Failed(format!("{actual:?} is not {expected:?}")))
    }

    pub fn when(condition: bool) -> Result<Passed, Failed> {
        condition.then_some(Passed).ok_or_else(|| Failed(Passed::UNMET.to_owned()))
    }

    pub fn succeeded<Value, Failure: fmt::Display>(outcome: Result<Value, Failure>) -> Result<Passed, Failed> {
        outcome.map(|_value| Passed).map_err(Failed::from)
    }

    pub fn all(checks: impl IntoIterator<Item = Result<Passed, Failed>>) -> Result<Passed, Failed> {
        let last = checks.into_iter().try_fold(None, |_, check| check.map(Some))?;
        last.ok_or_else(|| Failed(Passed::NONE.to_owned()))
    }

    const UNMET: &'static str = "the test's condition did not hold";
    const NONE: &'static str = "no check ran, so nothing passed";
}

impl Termination for Passed {
    fn report(self) -> ExitCode {
        ExitCode::SUCCESS
    }
}
