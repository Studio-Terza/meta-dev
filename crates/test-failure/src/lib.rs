use std::fmt;
use std::process::ExitCode;

use console_ports::Shown;
pub use file_ports::{Location, Text};
use golden_recorder::Record;
use json_ports::{Decode, Format};
pub use newtype::Newtype;
use proptest::arbitrary::{Arbitrary, any};
use proptest::collection::{SizeRange, vec};
use proptest::sample::select;
use proptest::strategy::{BoxedStrategy, NewTree, Strategy, Union};
use proptest::test_runner::{Config, RngSeed, TestCaseError, TestRunner};
use toml_ports::Toml;

#[derive(Debug)]
pub struct Drawn<Value>(BoxedStrategy<Value>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trials {
    Seeded,
    Fresh,
}

#[derive(PartialEq, Eq)]
pub struct Failed(Vec<Fault>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Fault {
    Said(Shown),
    Recorded(Record),
    Differed(Shown),
}

#[derive(Debug)]
#[non_exhaustive]
pub struct Passed;

#[derive(Debug)]
pub struct Golden {
    held: Shown,
    path: Location,
}

#[derive(Debug)]
pub struct Cases;

#[derive(Debug)]
struct Machine;

#[macro_export]
macro_rules! golden {
    ($relative:literal) => {
        $crate::Golden::embedded(
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", $relative)),
            $crate::Location::from(concat!(env!("CARGO_MANIFEST_DIR"), "/", $relative)),
        )
    };
}

#[macro_export]
macro_rules! cases {
    ($relative:literal) => {
        $crate::Cases::parsed(
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", $relative)),
            &$crate::Location::from($relative),
        )
    };
}

impl<Failure: fmt::Display> From<Failure> for Failed {
    fn from(failure: Failure) -> Failed {
        Failed::said(failure)
    }
}

impl Failed {
    fn said(reason: impl fmt::Display) -> Failed {
        Failed(vec![Fault::Said(Shown::said(reason))])
    }
}

impl fmt::Debug for Failed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let written = self.0.iter().map(|fault| match fault {
            Fault::Said(shown) => writeln!(formatter, "{shown}"),
            Fault::Differed(shown) => writeln!(formatter, "golden-differs\n{shown}"),
            Fault::Recorded(record) => writeln!(formatter, "{record}"),
        });
        written.collect()
    }
}

impl Machine {
    const RECORDING: Option<&'static str> = option_env!("RECORD_GOLDENS");
    const ROOTS: [Option<&'static str>; 2] = [option_env!("HOME"), option_env!("TMPDIR")];

    fn unleaked<'shown>(named: &Location, shown: &'shown Shown) -> Result<&'shown Shown, Failed> {
        let given = Machine::ROOTS.into_iter().flatten();
        let roots = given.map(|root| Location::from(root).components().collect::<Location>());
        let leaked = roots.filter(|root| root.parent().is_some()).find(|root| Machine::started(root, shown).is_some());
        leaked.map_or(Ok(shown), |root| {
            Err(Failed::said(format_args!(
                "{} shows {}, a directory of the machine running the test; show paths relative to the test's own root",
                named.display(),
                root.display()
            )))
        })
    }

    fn started<'root>(root: &'root Location, shown: &Shown) -> Option<&'root Location> {
        let text = shown.to_string();
        let spelled = root.display().to_string();
        let named = |letter: char| letter.is_alphanumeric() || matches!(letter, '-' | '_' | '.' | '~');
        let found = text.match_indices(&spelled).find(|(at, _)| {
            let before = text.get(..*at).and_then(|head| head.chars().next_back());
            let after = text.get(at + spelled.len()..).and_then(|tail| tail.chars().next());
            !before.is_some_and(named) && !after.is_some_and(named)
        });
        found.map(|_whole| root)
    }
}

impl Golden {
    #[must_use]
    pub fn embedded(held: impl fmt::Display, path: Location) -> Golden {
        Golden { held: Shown::said(held), path }
    }

    pub fn checked(&self, shown: impl fmt::Display) -> Result<ExitCode, Failed> {
        let rendered = Shown::said(shown);
        let vetted = Machine::unleaked(&self.path, &rendered)?;
        let named = self.path.display();
        match (self.held == *vetted, Machine::RECORDING) {
            (true, _) => Ok(ExitCode::SUCCESS),
            (false, Some(_recording)) => Err(Failed(vec![Fault::Recorded(Record::new(&self.path, vetted))])),
            (false, None) => Err(Failed(vec![Fault::Differed(Shown::said(format_args!(
                "{named} differs from what was shown; record it with RECORD_GOLDENS=1 cargo test 2>&1 | cargo run -p golden-recorder:\n{vetted}"
            )))])),
        }
    }
}

impl Cases {
    pub fn parsed<Read: Decode>(text: impl fmt::Display, named: &Location) -> Result<Read, Failed> {
        let shown = Shown::said(text);
        Ok(Toml::read(&Machine::unleaked(named, &shown)?.to_string())?)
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

    pub fn always<Value: fmt::Debug + 'static>(
        values: &Drawn<Value>,
        holds: impl Fn(Value) -> Result<ExitCode, Failed>,
    ) -> Result<ExitCode, Failed> {
        values.tried(Trials::Seeded, holds)
    }

    pub fn all(checks: impl IntoIterator<Item = Result<ExitCode, Failed>>) -> Result<ExitCode, Failed> {
        let checked: Vec<Vec<Fault>> = checks
            .into_iter()
            .map(|check| match check {
                Ok(_passed) => Vec::new(),
                Err(Failed(more)) => more,
            })
            .collect();
        let ran = checked.len();
        let faults: Vec<Fault> = checked.into_iter().flatten().collect();
        match (ran, faults.first()) {
            (0, _) => Err(Failed::said(Passed::NONE)),
            (_, Some(_fault)) => Err(Failed(faults)),
            (_, None) => Ok(ExitCode::SUCCESS),
        }
    }

    const NONE: &'static str = "no check ran, so nothing passed";
    const MISSING: &'static str = "the evidence the check looked for was not found";
}

impl<Value: fmt::Debug + 'static> Drawn<Value> {
    pub fn of(values: impl Strategy<Value = Value> + 'static) -> Drawn<Value> {
        Drawn(values.boxed())
    }

    #[must_use]
    pub fn any() -> Drawn<Value>
    where
        Value: Arbitrary,
    {
        Drawn::of(any::<Value>())
    }

    #[must_use]
    pub fn chosen(values: Vec<Value>) -> Drawn<Value>
    where
        Value: Clone,
    {
        Drawn::of(select(values))
    }

    #[must_use]
    pub fn either(choices: Vec<Drawn<Value>>) -> Drawn<Value> {
        Drawn::of(Union::new(choices.into_iter().map(|choice| choice.0)))
    }

    pub fn mapped<To: fmt::Debug + 'static>(self, map: impl Fn(Value) -> To + 'static) -> Drawn<To> {
        Drawn::of(self.0.prop_map(map))
    }

    pub fn many(self, sizes: impl Into<SizeRange>) -> Drawn<Vec<Value>> {
        Drawn::of(vec(self.0, sizes))
    }

    pub fn tried(&self, trials: Trials, holds: impl Fn(Value) -> Result<ExitCode, Failed>) -> Result<ExitCode, Failed> {
        let held = |value| holds(value).map(drop).map_err(|failed| TestCaseError::fail(format!("{failed:?}")));
        Passed::succeeded(trials.runner().run(&self.0, held))
    }
}

impl Trials {
    fn runner(self) -> TestRunner {
        let config = Config::default();
        TestRunner::new(match self {
            Trials::Seeded => Config { rng_seed: RngSeed::Fixed(0), max_local_rejects: config.cases, ..config },
            Trials::Fresh => config,
        })
    }
}

impl<Value> Clone for Drawn<Value> {
    fn clone(&self) -> Drawn<Value> {
        Drawn(self.0.clone())
    }
}

impl<Value: fmt::Debug> Strategy for Drawn<Value> {
    type Tree = <BoxedStrategy<Value> as Strategy>::Tree;
    type Value = Value;

    fn new_tree(&self, runner: &mut TestRunner) -> NewTree<Drawn<Value>> {
        self.0.new_tree(runner)
    }
}
