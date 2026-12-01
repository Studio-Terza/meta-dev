use std::ffi::{OsStr, OsString};
use std::iter;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use console_ports::Inherited;
use design::{Lint, Verdict};
use file_ports::{Bytes, Disk, FileFailure, Files};
use invariants::{Ignoring, ignored};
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
    file: &'static str,
    manifest: Vec<u8>,
    source: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
struct Run {
    verdict: Verdict,
    err: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
enum Syntax {
    Name,
    Ty,
    Expression,
    Function,
    Item,
    File,
}

#[test]
fn no_input_panics_the_runner_or_breaks_its_promises() -> Result<ExitCode, Failed> {
    let seconds =
        Inherited.variable(OsStr::new(SECONDS)).and_then(|text| text.to_str()?.parse().ignoring(Ignored::Unset));
    let deadline = Wall::now().after(Elapsed::from(Duration::from_secs(seconds.unwrap_or(DEFAULT_SECONDS))));
    let inputs = Input::all();
    Passed::all(iter::repeat_with(Wall::now).take_while(|now| *now < deadline).map(|_| {
        let batch: Result<(), TestError<Input>> =
            TestRunner::new(Config { cases: BATCH, failure_persistence: None, ..Config::default() })
                .run(&inputs, |input| input.checked().map(|_run| ()));
        Passed::succeeded(batch)
    }))
}

impl Input {
    fn sourced(file: &'static str, text: String) -> Input {
        Input { file, manifest: MANIFEST.as_bytes().to_vec(), source: text.into_bytes() }
    }

    fn all() -> BoxedStrategy<Input> {
        let files = select(FILES.to_vec());
        prop_oneof![
            (files.clone(), vec(any::<u8>(), 0..BYTES))
                .prop_map(|(file, source)| Input { source, ..Input::sourced(file, String::new()) }),
            vec(any::<u8>(), 0..BYTES)
                .prop_map(|manifest| Input { manifest, ..Input::sourced("src/lib.rs", String::new()) }),
            (files.clone(), Syntax::File.strategy(), any::<Index>(), any::<u8>(), 0..4_u8).prop_map(
                |(file, text, place, byte, kind)| Input {
                    source: Syntax::damaged(text.as_bytes(), place, byte, kind),
                    ..Input::sourced(file, String::new())
                }
            ),
            (files.clone(), select(SHELLS.to_vec()), 1..DEEPEST, Syntax::Expression.strategy()).prop_map(
                |(file, [open, close], depth, core)| Input::sourced(
                    file,
                    format!("fn deep() {{ {}{core}{} }}", open.repeat(depth), close.repeat(depth))
                )
            ),
            (files, select(LINKS.to_vec()), 1..LONGEST).prop_map(|(file, link, length)| Input::sourced(
                file,
                format!("fn long() {{ x{} }}", link.repeat(length))
            )),
        ]
        .boxed()
    }

    fn placed(&self) -> Result<TempDir, FileFailure> {
        let root = TempDir::new()?;
        let source = root.path().join(self.file);
        source.parent().map(|directory| Disk.create_directories(directory)).transpose()?;
        Disk.write(&root.path().join(MANIFEST_FILE), Bytes::new(self.manifest.clone()))?;
        Disk.write(&source, Bytes::new(self.source.clone()))?;
        Ok(root)
    }

    fn run(root: &Path) -> Run {
        let mut err = Vec::new();
        let verdict = Lint::from_args([OsString::from(ROOT)]).verdict(&Disk, root, &mut Vec::new(), &mut err);
        Run { verdict, err }
    }

    fn checked(self) -> Result<Run, TestCaseError> {
        let root = self.placed().map_err(|unplaced| TestCaseError::fail(unplaced.to_string()))?;
        let run = Input::run(root.path());
        prop_assert_eq!(&run, &Input::run(root.path()), "two runs of the runner disagreed");
        prop_assert_eq!(
            run.err.is_empty(),
            run.verdict == Verdict::Clean,
            "a run explains itself exactly when it fails: {}",
            run.err.escape_ascii()
        );
        Ok(run)
    }
}

impl Syntax {
    fn pick(table: &'static [&'static str]) -> BoxedStrategy<String> {
        select(table).prop_map(str::to_owned).boxed()
    }

    fn list(each: BoxedStrategy<String>) -> BoxedStrategy<String> {
        vec(each, 0..LISTED).prop_map(|parts| parts.join(", ")).boxed()
    }

    fn strategy(self) -> BoxedStrategy<String> {
        let [named, typed] = [Syntax::Name, Syntax::Ty].map(|rule| move || rule.strategy());
        match self {
            Syntax::Name => prop_oneof![Syntax::pick(&LEAVES), "[a-z_][a-z0-9_]{0,8}x"].boxed(),
            Syntax::Ty => Syntax::pick(&TYPES)
                .prop_recursive(4, 48, 4, |inner| {
                    prop_oneof![
                        inner.clone().prop_map(|ty| format!("Vec<{ty}>")),
                        inner.clone().prop_map(|ty| format!("&mut {ty}")),
                        Syntax::list(inner).prop_map(|tys| format!("({tys})"))
                    ]
                })
                .boxed(),
            Syntax::Expression => named()
                .prop_recursive(4, 48, 4, move |inner| {
                    prop_oneof![
                        (named(), Syntax::list(inner.clone())).prop_map(|(name, args)| format!("{name}({args})")),
                        (inner.clone(), named()).prop_map(|(on, name)| format!("{on}.{name}()")),
                        (inner.clone(), inner.clone())
                            .prop_map(|(test, then)| format!("if {test} {{ {then} }} else {{ 0 }}")),
                        (inner.clone(), inner.clone())
                            .prop_map(|(on, arm)| format!("match {on} {{ Some(v) if v => {arm}, _ => 0 }}")),
                        (inner.clone(), inner.clone())
                            .prop_map(|(over, body)| format!("for i in {over} {{ {body}; }}")),
                        inner.clone().prop_map(|value| format!("|v: u8| {{ let y = {value}; y }}")),
                        inner.clone().prop_map(|value| format!("unsafe {{ {value}? }}")),
                        Syntax::list(inner).prop_map(|args| format!("vec![{args}]")),
                    ]
                })
                .boxed(),
            Syntax::Function => {
                let expression = || Syntax::Expression.strategy();
                let statement = prop_oneof![
                    expression().prop_map(|value| format!("{value};")),
                    (named(), expression()).prop_map(|(name, value)| format!("let {name} = {value};")),
                ];
                let statements = vec(statement, 0..LISTED).prop_map(|parts| parts.join(" "));
                (Syntax::pick(&ATTRIBUTES), Syntax::pick(&VISIBILITY), named(), typed(), typed(), statements)
                    .prop_map(|(attribute, vis, name, taken, given, body)| {
                        format!("{attribute} {vis}fn {name}<'a>(a: {taken}) -> {given} {{ {body} }}")
                    })
                    .boxed()
            }
            Syntax::Item => {
                let declaration = prop_oneof![
                    (Syntax::pick(&ATTRIBUTES), Syntax::pick(&VISIBILITY), named(), typed()).prop_map(
                        |(attribute, vis, name, ty)| format!(
                            "{attribute} {vis}struct {name}<'a> {{ {vis}field: {ty} }}"
                        )
                    ),
                    (named(), named(), typed()).prop_map(|(name, variant, ty)| format!(
                        "enum {name} {{ {variant}({ty}), Other {{ a: u8 }}, Unit }}"
                    )),
                    (named(), typed(), Syntax::Expression.strategy())
                        .prop_map(|(name, ty, value)| format!("pub const {name}: {ty} = {value};")),
                ];
                prop_oneof![Syntax::Function.strategy(), declaration, Syntax::pick(&FLAT)]
                    .prop_recursive(4, 48, 4, move |inner| {
                        let items = vec(inner, 0..LISTED).prop_map(|parts| parts.join("\n"));
                        let members = vec(Syntax::Function.strategy(), 0..LISTED).prop_map(|parts| parts.join("\n"));
                        prop_oneof![
                            (named(), items.clone()).prop_map(|(name, body)| format!("mod {name} {{ {body} }}")),
                            items.prop_map(|body| format!("#[cfg(test)] mod tests {{ use super::*; {body} }}")),
                            (named(), named(), members.clone())
                                .prop_map(|(ty, tr, body)| format!("impl {tr} for {ty} {{ {body} }}")),
                            (named(), members).prop_map(|(name, body)| format!("pub trait {name}: Sized {{ {body} }}")),
                        ]
                    })
                    .boxed()
            }
            Syntax::File => vec(Syntax::Item.strategy(), 0..ITEMS).prop_map(|items| items.join("\n")).boxed(),
        }
    }

    fn damaged(bytes: &[u8], place: Index, byte: u8, kind: u8) -> Vec<u8> {
        let at = place.index(bytes.len().saturating_add(1));
        let kept = bytes.iter().take(at).copied();
        match kind {
            0 => bytes.to_vec(),
            1 => kept.collect(),
            2 => kept
                .chain(bytes.get(at).map(|found| found ^ (byte | 1)))
                .chain(bytes.iter().skip(at.saturating_add(1)).copied())
                .collect(),
            _ => kept.chain([byte]).chain(bytes.iter().skip(at).copied()).collect(),
        }
    }
}
