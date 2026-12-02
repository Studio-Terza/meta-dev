use std::ffi::{OsStr, OsString};
use std::process::ExitCode;
use std::time::Duration;

use console_ports::Argument;
use console_ports::Inherited;
use design::{Lint, Root, Verdict};
use file_ports::{Bytes, Disk, FileFailure, Files, Location};
use invariants::{Ignoring, ignored};
use newtype::{Arbitrary, Display, Newtype};
use pipeline::{Frontier, Walk, Walked};
use proptest::collection::vec;
use proptest::prelude::{BoxedStrategy, Strategy, any, prop_assert_eq, prop_oneof};
use proptest::sample::{Index, select};
use proptest::test_runner::{Config, TestCaseError, TestError, TestRunner};
use tempfile::TempDir;
use test_failure::{Failed, Passed};
use timer_ports::{Elapsed, Wall};

ignored! {
    enum Ignored {
        Unset => "an unset or unreadable FUZZ_SECONDS is the default budget",
    }
}

const ROOT: &str = ".";
const MANIFEST_FILE: &str = "Cargo.toml";
const MANIFEST: &str = "[package]\nname = \"fuzzed\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const FILES: [&str; 3] = ["src/lib.rs", "src/main.rs", "tests/fuzzed.rs"];
const LEAVES: [&str; 13] = [
    "0",
    "x",
    "\"text\"",
    "'c'",
    "true",
    "()",
    "None",
    "Self::new()",
    "std::process::Command::new(\"ls\")",
    "std::fs::remove_dir_all(\"p\")",
    "is_ready",
    "from_str",
    "ports",
];
const TYPES: [&str; 10] = [
    "u8",
    "String",
    "&'a str",
    "Vec<u8>",
    "Option<Foo>",
    "Box<dyn Bar>",
    "(u8, u8)",
    "[u8; 4]",
    "bool",
    "Result<(), Foo>",
];
const FLAT: [&str; 10] = [
    "use std::process::Command;",
    "use std::fs::{self, remove_dir_all as gone};",
    "use std::*;",
    "pub use super::x::y;",
    "// note",
    "/// doc",
    "//! inner",
    "macro_rules! m { ($x:expr) => { $x + 1 }; }",
    "union U { a: u8, b: u16 }",
    "type T<'a> = &'a u8;",
];
const ATTRIBUTES: [&str; 6] = ["", "#[test]", "#[cfg(test)]", "#[allow(dead_code)]", "#[derive(Debug)]", "#[must_use]"];
const VISIBILITY: [&str; 3] = ["", "pub ", "pub(crate) "];

macro_rules! picked {
    ($table:expr) => {
        select(&$table[..]).prop_map(|picked| Source(String::from(picked))).boxed()
    };
}
const SHELLS: [[&str; 2]; 6] = [["(", ")"], ["{ ", " }"], ["[", "]"], ["-", ""], ["&", ""], ["match x { _ => ", " }"]];
const LINKS: [&str; 5] = [".m()", " + 1", "?", " as u8", ".0"];
const DEEPEST: usize = 140;
const LONGEST: usize = 30_000;
const BYTES: usize = 512;
const LISTED: usize = 4;
const ITEMS: usize = 10;
const BATCH: u32 = 64;
const SECONDS: &str = "FUZZ_SECONDS";
const DEFAULT_SECONDS: u64 = 5;

#[derive(Clone, Debug)]
struct Input {
    file: Named,
    manifest: Bytes,
    source: Bytes,
}

#[derive(Debug, PartialEq, Eq)]
struct Run {
    verdict: Verdict,
    err: Bytes,
}

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Named(&'static str);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
struct Source(String);

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
struct Byte(u8);

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
enum Damage {
    Kept,
    Cut,
    Flipped,
    Inserted,
}

struct Syntax;

trait Rule {
    fn strategy() -> BoxedStrategy<Source>;
}

struct Name;

struct Ty;

struct Expression;

struct Function;

#[derive(Debug)]
struct Batches {
    deadline: Wall,
    inputs: BoxedStrategy<Input>,
    ran: Option<Result<ExitCode, Failed>>,
}

struct Item;

struct File;

#[test]
fn no_input_panics_the_runner_or_breaks_its_promises() -> Result<ExitCode, Failed> {
    let seconds =
        Inherited.variable(OsStr::new(SECONDS)).and_then(|text| text.to_str()?.parse().ignoring(Ignored::Unset));
    let deadline = Wall::now().after(Elapsed::from(Duration::from_secs(seconds.unwrap_or(DEFAULT_SECONDS))));
    Walk::walked(Batches { deadline, inputs: Input::all(), ran: None })
}

impl Frontier for Batches {
    type Reached = Result<ExitCode, Failed>;

    fn stepped(self) -> Walked<Batches, Result<ExitCode, Failed>> {
        let Batches { deadline, inputs, ran } = self;
        match ran {
            Some(Err(failed)) => Walked::Reached(Err(failed)),
            _ if Wall::now() >= deadline => Walked::Reached(Passed::all(ran)),
            Some(Ok(_)) | None => {
                let batch: Result<(), TestError<Input>> =
                    TestRunner::new(Config { cases: BATCH, failure_persistence: None, ..Config::default() })
                        .run(&inputs, |input| input.checked().map(|_run| ()));
                Walked::Going(Batches { deadline, inputs, ran: Some(Passed::succeeded(batch)) })
            }
        }
    }
}

impl Input {
    fn sourced(file: Named, text: &Source) -> Input {
        Input { file, manifest: Bytes::from(MANIFEST), source: Bytes::from(text) }
    }

    fn all() -> BoxedStrategy<Input> {
        let files = select(FILES.to_vec()).prop_map(Named);
        let blank = Source::new(String::new());
        let unwritten = blank.clone();
        let bare = blank.clone();
        prop_oneof![
            (files.clone(), vec(any::<u8>(), 0..BYTES))
                .prop_map(move |(file, source)| Input { source: Bytes::new(source), ..Input::sourced(file, &blank) }),
            vec(any::<u8>(), 0..BYTES).prop_map(move |manifest| Input {
                manifest: Bytes::new(manifest),
                ..Input::sourced(Named(FILES[0]), &unwritten)
            }),
            (files.clone(), File::strategy(), any::<Index>(), any::<Byte>(), any::<Damage>()).prop_map(
                move |(file, text, place, byte, damage)| Input {
                    source: Syntax::damaged(&text, place, byte, damage),
                    ..Input::sourced(file, &bare)
                }
            ),
            (files.clone(), select(SHELLS.to_vec()), 1..DEEPEST, Expression::strategy()).prop_map(
                |(file, [open, close], depth, core)| Input::sourced(
                    file,
                    &Source(format!("fn deep() {{ {}{core}{} }}", open.repeat(depth), close.repeat(depth)))
                )
            ),
            (files, select(LINKS.to_vec()), 1..LONGEST).prop_map(|(file, link, length)| Input::sourced(
                file,
                &Source(format!("fn long() {{ x{} }}", link.repeat(length)))
            )),
        ]
        .boxed()
    }

    fn placed(&self) -> Result<TempDir, FileFailure> {
        let root = TempDir::new()?;
        let place = Location::from(root.path());
        let source = place.join(self.file.0);
        source.parent().map(|directory| Disk.create_directories(&directory)).transpose()?;
        Disk.write(&place.join(MANIFEST_FILE), self.manifest.clone())?;
        Disk.write(&source, self.source.clone())?;
        Ok(root)
    }

    fn run(root: &Root) -> Run {
        let mut err = Vec::new();
        let named = [Argument::new(OsString::from(ROOT))];
        let verdict = Lint::from_args(&named).verdict(&Disk, root, &mut Vec::new(), &mut err);
        Run { verdict, err: Bytes::new(err) }
    }

    fn checked(self) -> Result<Run, TestCaseError> {
        let placed = self.placed().map_err(|unplaced| TestCaseError::fail(unplaced.to_string()))?;
        let root = Root::new(Location::from(placed.path()));
        let run = Input::run(&root);
        prop_assert_eq!(&run, &Input::run(&root), "two runs of the runner disagreed");
        prop_assert_eq!(
            run.err.read().is_empty(),
            run.verdict == Verdict::Clean,
            "a run explains itself exactly when it fails: {}",
            run.err.read().escape_ascii()
        );
        Ok(run)
    }
}

impl Syntax {
    fn list(each: BoxedStrategy<Source>) -> BoxedStrategy<Source> {
        vec(each, 0..LISTED).prop_map(|parts| Syntax::joined(&parts, Between::Comma)).boxed()
    }

    fn joined(parts: &[Source], between: Between) -> Source {
        let spelled: &'static str = between.into();
        Source(parts.iter().map(|part| part.0.as_str()).collect::<Vec<&str>>().join(spelled))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr)]
enum Between {
    #[strum(serialize = ", ")]
    Comma,
    #[strum(serialize = " ")]
    Space,
    #[strum(serialize = "\n")]
    Line,
}

impl Rule for Name {
    fn strategy() -> BoxedStrategy<Source> {
        prop_oneof![picked!(LEAVES), "[a-z_][a-z0-9_]{0,8}x".prop_map(Source)].boxed()
    }
}

impl Rule for Ty {
    fn strategy() -> BoxedStrategy<Source> {
        picked!(TYPES)
            .prop_recursive(4, 48, 4, |inner| {
                prop_oneof![
                    inner.clone().prop_map(|ty| Source(format!("Vec<{ty}>"))),
                    inner.clone().prop_map(|ty| Source(format!("&mut {ty}"))),
                    Syntax::list(inner).prop_map(|tys| Source(format!("({tys})")))
                ]
            })
            .boxed()
    }
}

impl Rule for Expression {
    fn strategy() -> BoxedStrategy<Source> {
        Name::strategy()
            .prop_recursive(4, 48, 4, |inner| {
                prop_oneof![
                    (Name::strategy(), Syntax::list(inner.clone()))
                        .prop_map(|(name, args)| Source(format!("{name}({args})"))),
                    (inner.clone(), Name::strategy()).prop_map(|(on, name)| Source(format!("{on}.{name}()"))),
                    (inner.clone(), inner.clone())
                        .prop_map(|(test, then)| Source(format!("if {test} {{ {then} }} else {{ 0 }}"))),
                    (inner.clone(), inner.clone())
                        .prop_map(|(on, arm)| Source(format!("match {on} {{ Some(v) if v => {arm}, _ => 0 }}"))),
                    (inner.clone(), inner.clone())
                        .prop_map(|(over, body)| Source(format!("for i in {over} {{ {body}; }}"))),
                    inner.clone().prop_map(|value| Source(format!("|v: u8| {{ let y = {value}; y }}"))),
                    inner.clone().prop_map(|value| Source(format!("unsafe {{ {value}? }}"))),
                    Syntax::list(inner).prop_map(|args| Source(format!("vec![{args}]"))),
                ]
            })
            .boxed()
    }
}

impl Rule for Function {
    fn strategy() -> BoxedStrategy<Source> {
        let statement = prop_oneof![
            Expression::strategy().prop_map(|value| Source(format!("{value};"))),
            (Name::strategy(), Expression::strategy())
                .prop_map(|(name, value)| Source(format!("let {name} = {value};"))),
        ];
        let statements = vec(statement, 0..LISTED).prop_map(|parts| Syntax::joined(&parts, Between::Space));
        let picked = (picked!(ATTRIBUTES), picked!(VISIBILITY));
        (picked, Name::strategy(), Ty::strategy(), Ty::strategy(), statements)
            .prop_map(|((attribute, vis), name, taken, given, body)| {
                Source(format!("{attribute} {vis}fn {name}<'a>(a: {taken}) -> {given} {{ {body} }}"))
            })
            .boxed()
    }
}

impl Rule for Item {
    fn strategy() -> BoxedStrategy<Source> {
        let declaration = prop_oneof![
            (picked!(ATTRIBUTES), picked!(VISIBILITY), Name::strategy(), Ty::strategy()).prop_map(
                |(attribute, vis, name, ty)| Source(format!(
                    "{attribute} {vis}struct {name}<'a> {{ {vis}field: {ty} }}"
                ))
            ),
            (Name::strategy(), Name::strategy(), Ty::strategy()).prop_map(|(name, variant, ty)| Source(format!(
                "enum {name} {{ {variant}({ty}), Other {{ a: u8 }}, Unit }}"
            ))),
            (Name::strategy(), Ty::strategy(), Expression::strategy())
                .prop_map(|(name, ty, value)| Source(format!("pub const {name}: {ty} = {value};"))),
        ];
        prop_oneof![Function::strategy(), declaration, picked!(FLAT)]
            .prop_recursive(4, 48, 4, |inner| {
                let items = vec(inner, 0..LISTED).prop_map(|parts| Syntax::joined(&parts, Between::Line));
                let members =
                    vec(Function::strategy(), 0..LISTED).prop_map(|parts| Syntax::joined(&parts, Between::Line));
                prop_oneof![
                    (Name::strategy(), items.clone())
                        .prop_map(|(name, body)| Source(format!("mod {name} {{ {body} }}"))),
                    items.prop_map(|body| Source(format!("#[cfg(test)] mod tests {{ use super::*; {body} }}"))),
                    (Name::strategy(), Name::strategy(), members.clone())
                        .prop_map(|(ty, tr, body)| Source(format!("impl {tr} for {ty} {{ {body} }}"))),
                    (Name::strategy(), members)
                        .prop_map(|(name, body)| Source(format!("pub trait {name}: Sized {{ {body} }}"))),
                ]
            })
            .boxed()
    }
}

impl Rule for File {
    fn strategy() -> BoxedStrategy<Source> {
        vec(Item::strategy(), 0..ITEMS).prop_map(|items| Syntax::joined(&items, Between::Line)).boxed()
    }
}

impl Syntax {
    fn damaged(text: &Source, place: Index, byte: Byte, damage: Damage) -> Bytes {
        let bytes = text.0.as_bytes();
        let at = place.index(bytes.len().saturating_add(1));
        let kept = bytes.iter().take(at).copied();
        Bytes::new(match damage {
            Damage::Kept => bytes.to_vec(),
            Damage::Cut => kept.collect(),
            Damage::Flipped => kept
                .chain(bytes.get(at).map(|found| found ^ (byte.0 | 1)))
                .chain(bytes.iter().skip(at.saturating_add(1)).copied())
                .collect(),
            Damage::Inserted => kept.chain([byte.0]).chain(bytes.iter().skip(at).copied()).collect(),
        })
    }
}
