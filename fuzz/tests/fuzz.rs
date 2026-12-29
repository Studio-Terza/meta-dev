use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::ExitCode;
use std::time::Duration;

use console_ports::Argument;
use file_ports::{Bytes, Location};
use invariants::{Ignoring, ignored};
use lint::{Holding, Lint, Root, Verdict};
use newtype::Newtype;
use newtype_derive::{Arbitrary, Display, Newtype};
use pipeline::{Frontier, Walk, Walked};
use test_failure::{Bound, Drawn, Failed, Nesting, Passed, Runs, Trials};
use timer_ports::{Elapsed, Wall};

ignored! {
    enum Ignored {
        Unset => "an unset or unreadable FUZZ_SECONDS is the default budget",
    }
}

const ROOT: &str = ".";
const PLACE: &str = "fuzzed";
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
        Drawn::chosen($table.to_vec()).mapped(|picked| Source(String::from(picked)))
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
const SECONDS: Option<&str> = option_env!("FUZZ_SECONDS");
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

#[derive(Newtype, Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
struct At(usize);

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
enum Damage {
    Kept,
    Cut,
    Flipped,
    Inserted,
}

struct Syntax;

trait Rule {
    fn strategy() -> Drawn<Source>;
}

struct Name;

struct Ty;

struct Expression;

struct Function;

#[derive(Debug)]
struct Batches {
    deadline: Wall,
    inputs: Drawn<Input>,
    ran: Option<Result<ExitCode, Failed>>,
}

struct Item;

struct File;

#[test]
fn no_input_panics_the_runner_or_breaks_its_promises() -> Result<ExitCode, Failed> {
    let seconds = SECONDS.and_then(|text| text.parse().ignoring(Ignored::Unset));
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
                let batch = inputs.tried(Trials::Fresh(Runs::new(BATCH)), Input::checked);
                Walked::Going(Batches { deadline, inputs, ran: Some(batch) })
            }
        }
    }
}

impl Input {
    fn sourced(file: Named, text: &Source) -> Input {
        Input { file, manifest: Bytes::from(MANIFEST), source: Bytes::from(text) }
    }

    fn all() -> Drawn<Input> {
        let files = Drawn::chosen(FILES.to_vec()).mapped(Named);
        let blank = Source::new(String::new());
        let unwritten = blank.clone();
        let bare = blank.clone();
        let bytes = || Drawn::<u8>::any().many(0..BYTES);
        Drawn::either(vec![
            Drawn::of((files.clone(), bytes()))
                .mapped(move |(file, source)| Input { source: Bytes::new(source), ..Input::sourced(file, &blank) }),
            bytes().mapped(move |manifest| Input {
                manifest: Bytes::new(manifest),
                ..Input::sourced(Named(FILES[0]), &unwritten)
            }),
            Drawn::of((
                files.clone(),
                File::strategy(),
                Drawn::<At>::any(),
                Drawn::<Byte>::any(),
                Drawn::<Damage>::any(),
            ))
            .mapped(move |(file, text, place, byte, damage)| Input {
                source: Syntax::damaged(&text, place, byte, damage),
                ..Input::sourced(file, &bare)
            }),
            Drawn::of((files.clone(), Drawn::chosen(SHELLS.to_vec()), 1..DEEPEST, Expression::strategy())).mapped(
                |(file, [open, close], depth, core)| {
                    Input::sourced(
                        file,
                        &Source(format!("fn deep() {{ {}{core}{} }}", open.repeat(depth), close.repeat(depth))),
                    )
                },
            ),
            Drawn::of((files, Drawn::chosen(LINKS.to_vec()), 1..LONGEST)).mapped(|(file, link, length)| {
                Input::sourced(file, &Source(format!("fn long() {{ x{} }}", link.repeat(length))))
            }),
        ])
    }

    fn placed(&self) -> Holding {
        let place = Location::from(PLACE);
        Holding::from(BTreeMap::from([
            (place.join(MANIFEST_FILE), self.manifest.clone()),
            (place.join(self.file.0), self.source.clone()),
        ]))
    }

    fn run(holding: &Holding, root: &Root) -> Run {
        let mut err = Vec::new();
        let named = [Argument::new(OsString::from(ROOT))];
        let verdict = Lint::from_args(&named).verdict(holding, root, &mut Vec::new(), &mut err);
        Run { verdict, err: Bytes::new(err) }
    }

    fn checked(self) -> Result<ExitCode, Failed> {
        let files = self.placed();
        let root = Root::new(Location::from(PLACE));
        let run = Input::run(&files, &root);
        let explained = run.err.read().escape_ascii().to_string();
        Passed::all([
            Passed::equal(&run, &Input::run(&files, &root)),
            Passed::equal(&(run.err.read().is_empty(), &explained), &(run.verdict == Verdict::Clean, &explained)),
        ])
    }
}

impl Syntax {
    fn nesting() -> Nesting {
        Nesting { depth: Bound::new(4), size: Bound::new(48), branch: Bound::new(4) }
    }

    fn list(each: Drawn<Source>) -> Drawn<Source> {
        each.many(0..LISTED).mapped(|parts| Syntax::joined(&parts, Between::Comma))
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
    fn strategy() -> Drawn<Source> {
        Drawn::either(vec![picked!(LEAVES), Drawn::of("[a-z_][a-z0-9_]{0,8}x").mapped(Source)])
    }
}

impl Rule for Ty {
    fn strategy() -> Drawn<Source> {
        picked!(TYPES).nested(Syntax::nesting(), |inner| {
            Drawn::either(vec![
                inner.clone().mapped(|ty| Source(format!("Vec<{ty}>"))),
                inner.clone().mapped(|ty| Source(format!("&mut {ty}"))),
                Syntax::list(inner).mapped(|tys| Source(format!("({tys})"))),
            ])
        })
    }
}

impl Rule for Expression {
    fn strategy() -> Drawn<Source> {
        Name::strategy().nested(Syntax::nesting(), |inner| {
            let paired = || Drawn::of((inner.clone(), inner.clone()));
            Drawn::either(vec![
                Drawn::of((Name::strategy(), Syntax::list(inner.clone())))
                    .mapped(|(name, args)| Source(format!("{name}({args})"))),
                Drawn::of((inner.clone(), Name::strategy())).mapped(|(on, name)| Source(format!("{on}.{name}()"))),
                paired().mapped(|(test, then)| Source(format!("if {test} {{ {then} }} else {{ 0 }}"))),
                paired().mapped(|(on, arm)| Source(format!("match {on} {{ Some(v) if v => {arm}, _ => 0 }}"))),
                paired().mapped(|(over, body)| Source(format!("for i in {over} {{ {body}; }}"))),
                inner.clone().mapped(|value| Source(format!("|v: u8| {{ let y = {value}; y }}"))),
                inner.clone().mapped(|value| Source(format!("unsafe {{ {value}? }}"))),
                Syntax::list(inner).mapped(|args| Source(format!("vec![{args}]"))),
            ])
        })
    }
}

impl Rule for Function {
    fn strategy() -> Drawn<Source> {
        let statement = Drawn::either(vec![
            Expression::strategy().mapped(|value| Source(format!("{value};"))),
            Drawn::of((Name::strategy(), Expression::strategy()))
                .mapped(|(name, value)| Source(format!("let {name} = {value};"))),
        ]);
        let statements = statement.many(0..LISTED).mapped(|parts| Syntax::joined(&parts, Between::Space));
        let picked = Drawn::of((picked!(ATTRIBUTES), picked!(VISIBILITY)));
        Drawn::of((picked, Name::strategy(), Ty::strategy(), Ty::strategy(), statements)).mapped(
            |((attribute, vis), name, taken, given, body)| {
                Source(format!("{attribute} {vis}fn {name}<'a>(a: {taken}) -> {given} {{ {body} }}"))
            },
        )
    }
}

impl Rule for Item {
    fn strategy() -> Drawn<Source> {
        let declaration = Drawn::either(vec![
            Drawn::of((picked!(ATTRIBUTES), picked!(VISIBILITY), Name::strategy(), Ty::strategy())).mapped(
                |(attribute, vis, name, ty)| {
                    Source(format!("{attribute} {vis}struct {name}<'a> {{ {vis}field: {ty} }}"))
                },
            ),
            Drawn::of((Name::strategy(), Name::strategy(), Ty::strategy())).mapped(|(name, variant, ty)| {
                Source(format!("enum {name} {{ {variant}({ty}), Other {{ a: u8 }}, Unit }}"))
            }),
            Drawn::of((Name::strategy(), Ty::strategy(), Expression::strategy()))
                .mapped(|(name, ty, value)| Source(format!("pub const {name}: {ty} = {value};"))),
        ]);
        Drawn::either(vec![Function::strategy(), declaration, picked!(FLAT)]).nested(Syntax::nesting(), |inner| {
            let items = inner.many(0..LISTED).mapped(|parts| Syntax::joined(&parts, Between::Line));
            let members = Function::strategy().many(0..LISTED).mapped(|parts| Syntax::joined(&parts, Between::Line));
            Drawn::either(vec![
                Drawn::of((Name::strategy(), items.clone()))
                    .mapped(|(name, body)| Source(format!("mod {name} {{ {body} }}"))),
                items.mapped(|body| Source(format!("#[cfg(test)] mod tests {{ use super::*; {body} }}"))),
                Drawn::of((Name::strategy(), Name::strategy(), members.clone()))
                    .mapped(|(ty, tr, body)| Source(format!("impl {tr} for {ty} {{ {body} }}"))),
                Drawn::of((Name::strategy(), members))
                    .mapped(|(name, body)| Source(format!("pub trait {name}: Sized {{ {body} }}"))),
            ])
        })
    }
}

impl Rule for File {
    fn strategy() -> Drawn<Source> {
        Item::strategy().many(0..ITEMS).mapped(|items| Syntax::joined(&items, Between::Line))
    }
}

impl Syntax {
    fn damaged(text: &Source, place: At, byte: Byte, damage: Damage) -> Bytes {
        let bytes = text.0.as_bytes();
        let at = place.0 % bytes.len().saturating_add(1);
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
