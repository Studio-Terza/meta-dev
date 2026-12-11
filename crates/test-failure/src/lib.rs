use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::process::ExitCode;
use std::str::FromStr;

use console_ports::Shown;
pub use derive::Embedded;
pub use file_ports::{Location, Text};
use golden_recorder::Record;
use grammar::test_log::TestLine;
use json_ports::Decode;
use newtype::{Newtype, Wrapping};
use proptest::arbitrary::{Arbitrary, any};
use proptest::collection::{SizeRange, vec};
use proptest::option;
use proptest::sample::select;
use proptest::strategy::{BoxedStrategy, NewTree, Strategy, Union, ValueTree};
use proptest::string::string_regex;
use proptest::test_runner::{Config, RngSeed, TestCaseError, TestRunner};
use toml_ports::Toml;

#[derive(Debug)]
pub struct Drawn<Value>(BoxedStrategy<Value>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trials {
    Seeded,
    Fresh(Runs),
}

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Runs(u32);

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bound(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nesting {
    pub depth: Bound,
    pub size: Bound,
    pub branch: Bound,
}

#[derive(PartialEq, Eq)]
pub struct Failed(Vec<Fault>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Fault {
    Said(Reason),
    Recorded(Record),
    Differed(Reason),
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Reason(Shown);

#[derive(Debug)]
#[non_exhaustive]
pub struct Passed;

#[derive(Debug)]
pub struct Tree {
    base: Location,
    files: BTreeMap<Location, Text>,
}

#[derive(Clone, Debug)]
pub struct Held {
    pub path: Location,
    pub text: Text,
}

pub trait Embedded {
    fn tree() -> Tree;
}

#[derive(Debug)]
pub struct Golden {
    held: Shown,
    path: Location,
}

#[derive(Debug)]
pub struct Cases;

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Root(Location);

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pattern(&'static str);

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

#[macro_export]
macro_rules! round_trips {
    ($($kind:ident $spelled:ty => $strategy:expr;)+) => {
        #[test]
        fn every_rendered_value_reads_back_as_it_was_rendered()
        -> ::std::result::Result<::std::process::ExitCode, $crate::Failed> {
            $crate::Passed::all([$($crate::round_trips!(@ $kind $spelled, $strategy)),+])
        }
    };
    (@ parsed $spelled:ty, $strategy:expr) => {
        $crate::Passed::parsed::<$spelled>(&$strategy)
    };
    (@ spelled $spelled:ty, $strategy:expr) => {
        $crate::Passed::spelled::<$spelled>($crate::Pattern::new($strategy))
    };
    (@ read $spelled:ty, $strategy:expr) => {
        $crate::Passed::read($crate::Pattern::new($strategy), |text: &$crate::Text| {
            <$spelled as ::grammar::Grammar>::read(text.read()).map(|read| $crate::Text::new(read.to_string()))
        })
    };
}

impl<Failure: fmt::Display> From<Failure> for Failed {
    fn from(failure: Failure) -> Failed {
        Failed::said(failure)
    }
}

impl Failed {
    fn said(reason: impl fmt::Display) -> Failed {
        Failed(vec![Fault::Said(Reason(Shown::said(reason)))])
    }
}

impl fmt::Debug for Failed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = self
            .0
            .iter()
            .map(|fault| match fault {
                Fault::Said(Reason(shown)) => Ok(format!("{}\n", shown.read())),
                Fault::Differed(Reason(shown)) => Ok(format!("{}\n{}\n", TestLine::DIFFERED, shown.read())),
                Fault::Recorded(record) => {
                    let line = record.marked().map_err(|_unwritten| fmt::Error)?;
                    Ok(format!("{}\n", line.read()))
                }
            })
            .collect::<Result<String, fmt::Error>>()?;
        formatter.write_str(&shown)
    }
}

impl Tree {
    #[must_use]
    pub fn new(base: Location, files: BTreeMap<Location, Text>) -> Tree {
        Tree { base, files }
    }

    pub fn held(&self) -> impl Iterator<Item = Held> {
        self.files.iter().map(|(path, text)| Held { path: path.clone(), text: text.clone() })
    }

    #[must_use]
    pub fn folders(&self, directory: &Location) -> BTreeSet<Location> {
        let depth = directory.components().count();
        let inside = self.files.keys().filter_map(|path| path.under(directory));
        inside.filter_map(|path| path.components().nth(depth).map(|first| directory.join(first.spelled()))).collect()
    }

    #[must_use]
    pub fn golden(&self, relative: &Location) -> Golden {
        let held = self.files.get(relative).map_or_else(String::new, |text| text.read().to_owned());
        Golden { held: Shown::said(held), path: self.base.join(relative) }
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
    const RECORDING: Option<&'static str> = option_env!("RECORD_GOLDENS");
    const ROOTS: [Option<&'static str>; 2] = [option_env!("HOME"), option_env!("TMPDIR")];

    fn unleaked<'shown>(named: &Location, shown: &'shown Shown) -> Result<&'shown Shown, Failed> {
        let roots = Machine::ROOTS.into_iter().flatten().map(|root| Root(Location::from(root).normalized()));
        let leaked = roots.filter(|root| root.0.parent().is_some()).find(|root| root.started(shown).is_some());
        leaked.map_or(Ok(shown), |root| {
            Err(Failed::said(format_args!(
                "{} shows {}, a directory of the machine running the test; show paths relative to the test's own root",
                named.display(),
                root.0.display()
            )))
        })
    }
}

impl Golden {
    #[must_use]
    pub fn embedded(held: impl fmt::Display, path: Location) -> Golden {
        Golden { held: Shown::said(held), path }
    }

    pub fn checked(&self, shown: impl fmt::Display) -> Result<ExitCode, Failed> {
        let rendered = Shown::said(shown);
        let text: &str = Machine::unleaked(&self.path, &rendered)?.read();
        let named = self.path.display();
        match (self.held.read() == text, Machine::RECORDING) {
            (true, _) => Ok(ExitCode::SUCCESS),
            (false, Some(_recording)) => Err(Failed(vec![Fault::Recorded(Record::new(&self.path, &rendered))])),
            (false, None) => Err(Failed(vec![Fault::Differed(Reason(Shown::said(format_args!(
                "{named} differs from what was shown; record it with RECORD_GOLDENS=1 cargo test 2>&1 | cargo run -p golden-recorder:\n{}",
                rendered.read()
            ))))])),
        }
    }
}

impl Cases {
    pub fn parsed<Read: Decode>(text: impl fmt::Display, named: &Location) -> Result<Read, Failed> {
        let shown = Shown::said(text);
        let vetted: &str = Machine::unleaked(named, &shown)?.read();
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

    pub fn parsed<Spelled>(values: &Drawn<Spelled>) -> Result<ExitCode, Failed>
    where
        Spelled: fmt::Display + FromStr + PartialEq + fmt::Debug + 'static,
        Spelled::Err: fmt::Display,
    {
        Passed::all(values.samples()?.into_iter().map(|value| {
            let read = value.to_string().parse::<Spelled>().map_err(|unread| unread.to_string());
            Passed::equal(&read, &Ok(value))
        }))
    }

    pub fn spelled<Spelled>(texts: Pattern) -> Result<ExitCode, Failed>
    where
        Spelled: fmt::Display + FromStr,
        Spelled::Err: fmt::Display,
    {
        Passed::all(Passed::samples(texts)?.into_iter().map(|text| {
            let parsed = text.read().parse::<Spelled>();
            let reread = parsed.map(|read| Text::new(read.to_string())).map_err(|unread| unread.to_string());
            Passed::equal(&reread, &Ok(text))
        }))
    }

    pub fn read(texts: Pattern, reread: impl Fn(&Text) -> Option<Text>) -> Result<ExitCode, Failed> {
        Passed::all(Passed::samples(texts)?.into_iter().map(|text| Passed::equal(&reread(&text), &Some(text))))
    }

    pub fn samples(texts: Pattern) -> Result<Vec<Text>, Failed> {
        Drawn::matching(texts)?.samples()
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

    #[must_use]
    pub fn maybe(self) -> Drawn<Option<Value>> {
        Drawn::of(option::of(self.0))
    }

    #[must_use]
    pub fn nested(self, nesting: Nesting, grown: impl Fn(Drawn<Value>) -> Drawn<Value> + 'static) -> Drawn<Value> {
        let Nesting { depth, size, branch } = nesting;
        let [deepest, largest, widest] = [depth, size, branch].map(|bound| *bound.inner());
        Drawn::of(self.0.prop_recursive(deepest, largest, widest, move |inner| grown(Drawn(inner)).0))
    }

    pub fn samples(&self) -> Result<Vec<Value>, Failed> {
        let mut seeded = Trials::Seeded.runner();
        let cases = seeded.config().cases;
        let draw = |_case| self.0.new_tree(&mut seeded).map(|tree| tree.current()).map_err(Failed::from);
        (0..cases).map(draw).collect()
    }

    pub fn tried(&self, trials: Trials, holds: impl Fn(Value) -> Result<ExitCode, Failed>) -> Result<ExitCode, Failed> {
        let held = |value| holds(value).map(drop).map_err(|failed| TestCaseError::fail(format!("{failed:?}")));
        Passed::succeeded(trials.runner().run(&self.0, held))
    }
}

impl Drawn<Text> {
    pub fn matching(texts: Pattern) -> Result<Drawn<Text>, Failed> {
        Ok(Drawn::of(string_regex(texts.inner())?).mapped(Text::new))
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

impl Trials {
    fn runner(self) -> TestRunner {
        let config = Config::default();
        TestRunner::new(match self {
            Trials::Seeded => Config { rng_seed: RngSeed::Fixed(0), max_local_rejects: config.cases, ..config },
            Trials::Fresh(runs) => Config { cases: *runs.inner(), ..config },
        })
    }
}
