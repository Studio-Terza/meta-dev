use std::ffi::{OsStr, OsString};
use std::fmt;
use std::process::ExitCode;
use std::sync::OnceLock;

use console_ports::{Inherited, Shown};
pub use file_ports::Location;
use file_ports::{Bytes, Disk, Files};
use json_ports::Decode;
use newtype::Newtype;
use toml_ports::Toml;

#[derive(Debug, PartialEq, Eq)]
pub struct Failed(Reason);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Reason(Shown);

impl<Failure: fmt::Display> From<Failure> for Failed {
    fn from(failure: Failure) -> Failed {
        Failed::said(failure)
    }
}

impl Failed {
    fn said(reason: impl fmt::Display) -> Failed {
        Failed(Reason(Shown::said(reason)))
    }
}

#[derive(Debug)]
#[non_exhaustive]
pub struct Passed;

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Manifest(Location);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Relative(Location);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Fixture(Location);

#[derive(Debug)]
pub struct Golden(Fixture);

#[derive(Debug)]
pub struct Cases;

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Recording(OsString);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Root(Location);

#[derive(Debug)]
struct Machine {
    recording: Option<Recording>,
    roots: Vec<Root>,
}

#[macro_export]
macro_rules! fixture {
    ($relative:expr) => {
        $crate::Fixture::at(
            $crate::Manifest::new($crate::Location::from(env!("CARGO_MANIFEST_DIR"))),
            $crate::Relative::new($crate::Location::from($relative)),
        )
    };
}

#[macro_export]
macro_rules! golden {
    ($relative:expr) => {
        $crate::Golden::of($crate::fixture!($relative))
    };
}

#[macro_export]
macro_rules! cases {
    ($relative:expr) => {
        $crate::Cases::read(&$crate::fixture!($relative))
    };
}

impl Fixture {
    #[must_use]
    pub fn at(manifest: Manifest, relative: Relative) -> Fixture {
        let Manifest(mut path) = manifest;
        path.push(relative.0);
        Fixture(path)
    }
}

impl Root {
    fn started<'root>(&'root self, shown: &Shown) -> Option<&'root Root> {
        let text: &str = shown.read();
        let root = self.0.to_string_lossy();
        let named = |letter: char| letter.is_alphanumeric() || matches!(letter, '-' | '_' | '.' | '~');
        let found = text.match_indices(root.as_ref()).find(|(at, _)| {
            let before = text.get(..*at).and_then(|head| head.chars().next_back());
            let after = text.get(at + root.len()..).and_then(|tail| tail.chars().next());
            !before.is_some_and(named) && !after.is_some_and(named)
        });
        found.map(|_whole| self)
    }
}

impl Machine {
    const RECORD: &'static str = "RECORD_GOLDENS";
    const HOME: &'static str = "HOME";

    fn read() -> &'static Machine {
        static MACHINE: OnceLock<Machine> = OnceLock::new();
        MACHINE.get_or_init(|| {
            let home = Inherited.variable(OsStr::new(Machine::HOME)).map(Location::from);
            let roots = home.into_iter().chain([Inherited.temporary()]).map(|root| root.components().collect());
            Machine {
                recording: Inherited.variable(OsStr::new(Machine::RECORD)).map(Recording),
                roots: roots.filter(|root: &Location| root.parent().is_some()).map(Root).collect(),
            }
        })
    }

    fn unleaked<'shown>(&self, named: &Fixture, shown: &'shown Shown) -> Result<&'shown Shown, Failed> {
        let leaked = self.roots.iter().find_map(|root| root.started(shown));
        leaked.map_or(Ok(shown), |root| {
            Err(Failed::said(format_args!(
                "{} shows {}, a directory of the machine running the test; show paths relative to the test's own root",
                named.0.display(),
                root.0.display()
            )))
        })
    }
}

impl Golden {
    #[must_use]
    pub fn of(fixture: Fixture) -> Golden {
        Golden(fixture)
    }

    pub fn checked(&self, shown: impl fmt::Display) -> Result<ExitCode, Failed> {
        let machine = Machine::read();
        let rendered = Shown::said(shown);
        let vetted = machine.unleaked(&self.0, &rendered)?;
        let text: &str = vetted.read();
        machine.recording.as_ref().map(|_| Disk.write(&self.0.0, Bytes::from(text))).transpose()?;
        let golden = Disk.read_text(&self.0.0)?;
        (golden.read() == text).then_some(ExitCode::SUCCESS).ok_or_else(|| {
            Failed::said(format_args!(
                "{} differs from what was shown; rerun with {}=1 to record it:\n{}",
                self.0.0.display(),
                Machine::RECORD,
                rendered.read()
            ))
        })
    }
}

impl Cases {
    pub fn read<Read: Decode>(fixture: &Fixture) -> Result<Read, Failed> {
        let text = Shown::said(Disk.read_text(&fixture.0)?);
        let vetted: &str = Machine::read().unleaked(fixture, &text)?.read();
        Ok(Toml::read(vetted)?)
    }
}

impl Passed {
    pub fn equal<Value: PartialEq + fmt::Debug + ?Sized>(actual: &Value, expected: &Value) -> Result<ExitCode, Failed> {
        (actual == expected)
            .then_some(ExitCode::SUCCESS)
            .ok_or_else(|| Failed::said(format_args!("{actual:?} is not {expected:?}")))
    }

    pub fn found<Value>(evidence: Option<Value>) -> Result<ExitCode, Failed> {
        evidence.map(|_value| ExitCode::SUCCESS).ok_or_else(|| Failed::said(Passed::MISSING))
    }

    pub fn succeeded<Value, Failure: fmt::Display>(outcome: Result<Value, Failure>) -> Result<ExitCode, Failed> {
        outcome.map(|_value| ExitCode::SUCCESS).map_err(Failed::from)
    }

    pub fn all(checks: impl IntoIterator<Item = Result<ExitCode, Failed>>) -> Result<ExitCode, Failed> {
        let last = checks.into_iter().try_fold(None, |_, check| check.map(Some))?;
        last.ok_or_else(|| Failed::said(Passed::NONE))
    }

    const NONE: &'static str = "no check ran, so nothing passed";
    const MISSING: &'static str = "the evidence the check looked for was not found";
}
