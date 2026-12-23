use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::process::{ExitCode, Termination};
use std::str::FromStr;

use console_ports::Exit;
use file_ports::{Joint, Location, Text};
use golden_recorder::Record;
use grammar::test_log::Phrase;
use json_ports::{Decode, Json};
use newtype::Wrapping;
use newtype_derive::{Deserialize, Newtype};
use number_ports::Count;
use proptest::arbitrary::{Arbitrary, any};
use proptest::collection::vec;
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

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Runs(u32);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bound(u32);

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nesting {
    pub depth: Bound,
    pub size: Bound,
    pub branch: Bound,
}

#[derive(derive_more::Debug, PartialEq, Eq)]
#[debug("{_0}")]
pub struct Failed(Text);

#[derive(derive_more::Display, Clone, Copy, Debug)]
enum Missing {
    #[display("the evidence the check looked for was not found")]
    Evidence,
    #[display("no check ran, so nothing passed")]
    Check,
}

#[derive(derive_more::Display, Debug)]
struct Leaked(Location);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    held: Text,
    path: Location,
}

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Pattern(Text);

impl<Failure: fmt::Display> From<Failure> for Failed {
    fn from(failure: Failure) -> Failed {
        Failed(Text::told(&format_args!("{failure}\n")))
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
        let inside = self.files.keys().filter_map(|path| path.strip_prefix(directory).into_iter().next());
        inside.filter_map(|path| path.components().next().map(|first| directory.join(first))).collect()
    }

    #[must_use]
    pub fn golden(&self, relative: &Location) -> Golden {
        let held = self.files.get(relative).cloned().unwrap_or_default();
        Golden { held, path: self.base.join(relative) }
    }

    pub fn cases<Read: Decode>(&self, relative: &Location) -> Result<Read, Failed> {
        let held = self.files.get(relative).cloned().unwrap_or_default();
        Golden::unleaked(relative, &held)?;
        Ok(Toml::read(&held)?)
    }
}

impl Golden {
    pub fn checked(&self, shown: impl fmt::Display) -> Result<Passed, Failed> {
        let rendered = Text::told(&shown);
        Golden::unleaked(&self.path, &rendered)?;
        if self.held == rendered { Ok(Passed) } else { Err(Failed::differing(&self.path, &rendered)) }
    }

    fn unleaked(named: &Location, shown: &Text) -> Result<Passed, Failed> {
        match Leaked::among(shown) {
            None => Ok(Passed),
            Some(leaked) => Err(Failed::leaking(named, &leaked)),
        }
    }
}

impl Failed {
    fn differing(path: &Location, rendered: &Text) -> Failed {
        let recording =
            option_env!("RECORD_GOLDENS").map(|_recording| Record { path: path.clone(), text: rendered.clone() });
        match recording.map(|record| Json::Compact.written(&record)) {
            Some(Ok(record)) => Failed(Joint::Lines.joining([Text::told(&Phrase::Differed), record])),
            Some(Err(unwritten)) => Failed::from(unwritten),
            None => Failed::from(format_args!(
                "{}\n{path} differs from what was shown; record it with RECORD_GOLDENS=1 cargo test 2>&1 | cargo run -p golden-recorder:\n{rendered}",
                Phrase::Differed,
            )),
        }
    }

    fn leaking(named: &Location, leaked: &Leaked) -> Failed {
        Failed::from(format_args!(
            "{named} shows {leaked}, a directory of the machine running the test; show paths relative to the test's own root"
        ))
    }

    fn unequal(actual: &(impl fmt::Debug + ?Sized), expected: &(impl fmt::Debug + ?Sized)) -> Failed {
        Failed::from(format_args!("{actual:?} is not {expected:?}"))
    }
}

impl Leaked {
    fn among(shown: &Text) -> Option<Leaked> {
        let text: &str = shown.as_ref();
        let continued = |letter: char| letter.is_alphanumeric() || matches!(letter, '-' | '_' | '.' | '~');
        let machine = [option_env!("HOME"), option_env!("TMPDIR")];
        let roots = machine.into_iter().flatten().map(|root| Location::from(root).normalized());
        let leaked = roots.filter(|root| root.parent().is_some()).find(|root| {
            let spelled = root.to_string();
            text.match_indices(&spelled).any(|(at, _)| {
                let before = text.get(..at).and_then(|head| head.chars().next_back());
                let after = text.get(at + spelled.len()..).and_then(|tail| tail.chars().next());
                !before.is_some_and(continued) && !after.is_some_and(continued)
            })
        });
        leaked.map(Leaked)
    }
}

impl Termination for Passed {
    fn report(self) -> ExitCode {
        Exit::Clean.report()
    }
}

impl Passed {
    pub fn equal<Value: PartialEq + fmt::Debug + ?Sized>(actual: &Value, expected: &Value) -> Result<Passed, Failed> {
        (actual == expected).then_some(Passed).ok_or_else(|| Failed::unequal(actual, expected))
    }

    pub fn found<Value>(evidence: Option<Value>) -> Result<Passed, Failed> {
        evidence.map(|_value| Passed).ok_or_else(|| Failed::from(Missing::Evidence))
    }

    pub fn succeeded<Value, Failure: fmt::Display>(outcome: Result<Value, Failure>) -> Result<Passed, Failed> {
        outcome.map(|_value| Passed).map_err(Failed::from)
    }

    pub fn parsed<Spelled>(values: &Drawn<Spelled>) -> Result<Passed, Failed>
    where
        Spelled: fmt::Display + FromStr + PartialEq + fmt::Debug + 'static,
        Spelled::Err: fmt::Display,
    {
        Passed::all(values.samples()?.into_iter().map(|value| {
            let read = value.to_string().parse::<Spelled>().map_err(|unread| unread.to_string());
            Passed::equal(&read, &Ok(value))
        }))
    }

    pub fn spelled<Spelled>(texts: &Pattern) -> Result<Passed, Failed>
    where
        Spelled: fmt::Display + FromStr,
        Spelled::Err: fmt::Display,
    {
        Passed::all(Passed::samples(texts)?.into_iter().map(|text| {
            let parsed = text.as_ref().parse::<Spelled>();
            let reread = parsed.map(|read| Text::told(&read)).map_err(|unread| unread.to_string());
            Passed::equal(&reread, &Ok(text))
        }))
    }

    pub fn read(texts: &Pattern, reread: impl Fn(&Text) -> Option<Text>) -> Result<Passed, Failed> {
        Passed::all(Passed::samples(texts)?.into_iter().map(|text| Passed::equal(&reread(&text), &Some(text))))
    }

    pub fn samples(texts: &Pattern) -> Result<Vec<Text>, Failed> {
        Drawn::matching(texts)?.samples()
    }

    pub fn always<Value: fmt::Debug + 'static>(
        values: &Drawn<Value>,
        holds: impl Fn(Value) -> Result<Passed, Failed>,
    ) -> Result<Passed, Failed> {
        values.tried(Trials::Seeded, holds)
    }

    pub fn all(checks: impl IntoIterator<Item = Result<Passed, Failed>>) -> Result<Passed, Failed> {
        let checked: Vec<Result<Passed, Failed>> = checks.into_iter().collect();
        let faults: Vec<&Text> = checked
            .iter()
            .filter_map(|check| match check {
                Ok(_passed) => None,
                Err(Failed(shown)) => Some(shown),
            })
            .collect();
        match (checked.as_slice(), faults.as_slice()) {
            ([], _) => Err(Failed::from(Missing::Check)),
            (_, []) => Ok(Passed),
            (_, [..]) => Err(Failed(Joint::Run.joining(&faults))),
        }
    }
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

    #[must_use]
    pub fn many(self, most: Count) -> Drawn<Vec<Value>> {
        Drawn::of(vec(self.0, ..=most.taken()))
    }

    #[must_use]
    pub fn maybe(self) -> Drawn<Option<Value>> {
        Drawn::of(option::of(self.0))
    }

    #[must_use]
    pub fn nested(self, nesting: Nesting, grown: impl Fn(Drawn<Value>) -> Drawn<Value> + 'static) -> Drawn<Value> {
        let Nesting { depth, size, branch } = nesting;
        let [deepest, largest, widest] = [depth, size, branch].map(|bound| bound.0);
        Drawn::of(self.0.prop_recursive(deepest, largest, widest, move |inner| grown(Drawn(inner)).0))
    }

    pub fn samples(&self) -> Result<Vec<Value>, Failed> {
        let mut seeded = TestRunner::from(Trials::Seeded);
        let cases = Count::capped(seeded.config().cases.into());
        let draw = |_case| self.0.new_tree(&mut seeded).map(|tree| tree.current()).map_err(Failed::from);
        cases.each().map(draw).collect()
    }

    pub fn tried(&self, trials: Trials, holds: impl Fn(Value) -> Result<Passed, Failed>) -> Result<Passed, Failed> {
        let held = |value| holds(value).map(drop).map_err(|Failed(shown)| TestCaseError::fail(shown.to_string()));
        Passed::succeeded(TestRunner::from(trials).run(&self.0, held))
    }
}

impl Drawn<Text> {
    pub fn matching(texts: &Pattern) -> Result<Drawn<Text>, Failed> {
        Ok(Drawn::of(string_regex(texts.0.as_ref())?).mapped(Text::new))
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

impl From<Trials> for TestRunner {
    fn from(trials: Trials) -> TestRunner {
        let config = Config::default();
        TestRunner::new(match trials {
            Trials::Seeded => Config { rng_seed: RngSeed::Fixed(0), max_local_rejects: config.cases, ..config },
            Trials::Fresh(runs) => Config { cases: runs.0, ..config },
        })
    }
}
