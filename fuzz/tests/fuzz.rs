use std::collections::BTreeMap;
use std::ffi::OsString;
use std::time::Duration;

use console_ports::Argument;
use file_ports::{Bytes, Location, Text};
use invariants::{Ignoring, ignored};
use lint::{Holding, Lint, Root};
use newtype_derive::Arbitrary;
use number_ports::Count;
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
        Drawn::chosen($table.to_vec()).mapped(|picked| Text::from(picked))
    };
}
const SHELLS: [[&str; 2]; 6] = [["(", ")"], ["{ ", " }"], ["[", "]"], ["-", ""], ["&", ""], ["match x { _ => ", " }"]];
const LINKS: [&str; 5] = [".m()", " + 1", "?", " as u8", ".0"];
const DEEPEST: usize = 140;
const LONGEST: usize = 30_000;
const BYTES: Count = Count::new(511);
const LISTED: Count = Count::new(3);
const ITEMS: Count = Count::new(9);
const BATCH: u32 = 64;
const NESTING: Nesting = Nesting { depth: Bound::new(4), size: Bound::new(48), branch: Bound::new(4) };
const SECONDS: Option<&str> = option_env!("FUZZ_SECONDS");
const DEFAULT_SECONDS: u64 = 5;

#[derive(Clone, Debug)]
struct Input {
    file: Location,
    manifest: Bytes,
    source: Bytes,
}

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq, Eq)]
enum Damage {
    Kept,
    Cut,
    Flipped,
    Inserted,
}

struct Syntax;

trait Rule {
    fn strategy() -> Drawn<Text>;
}

struct Name;

struct Ty;

struct Expression;

struct Function;

#[derive(Debug)]
struct Batches {
    deadline: Wall,
    inputs: Drawn<Input>,
    ran: Option<Result<Passed, Failed>>,
}

struct Item;

struct File;

#[test]
fn no_input_panics_the_runner_or_breaks_its_promises() -> Result<Passed, Failed> {
    let seconds = SECONDS.and_then(|text| text.parse().ignoring(Ignored::Unset));
    let deadline = Wall::now().after(Elapsed::from(Duration::from_secs(seconds.unwrap_or(DEFAULT_SECONDS))));
    Walk::walked(Batches { deadline, inputs: Input::all(), ran: None })
}

impl Frontier for Batches {
    type Reached = Result<Passed, Failed>;

    fn stepped(self) -> Walked<Batches, Result<Passed, Failed>> {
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
    fn sourced(file: Location, text: &Text) -> Input {
        Input { file, manifest: Bytes::from(MANIFEST), source: Bytes::from(text) }
    }

    fn all() -> Drawn<Input> {
        let files = Drawn::chosen(FILES.map(Location::from).to_vec());
        let noise = || Drawn::<u8>::any().many(BYTES);
        Drawn::either(vec![
            Drawn::of((files.clone(), noise())).mapped(|(file, source)| Input {
                source: Bytes::new(source),
                ..Input::sourced(file, &Text::default())
            }),
            noise().mapped(|manifest| Input {
                manifest: Bytes::new(manifest),
                ..Input::sourced(Location::from(FILES[0]), &Text::default())
            }),
            Drawn::of((
                files.clone(),
                File::strategy(),
                Drawn::<usize>::any(),
                Drawn::<u8>::any(),
                Drawn::<Damage>::any(),
            ))
            .mapped(|(file, text, place, byte, damage)| {
                let bytes = text.as_ref().as_bytes();
                let at = place % bytes.len().saturating_add(1);
                let kept = bytes.iter().take(at).copied();
                let source = Bytes::new(match damage {
                    Damage::Kept => bytes.to_vec(),
                    Damage::Cut => kept.collect(),
                    Damage::Flipped => kept
                        .chain(bytes.get(at).map(|found| found ^ (byte | 1)))
                        .chain(bytes.iter().skip(at.saturating_add(1)).copied())
                        .collect(),
                    Damage::Inserted => kept.chain([byte]).chain(bytes.iter().skip(at).copied()).collect(),
                });
                Input { source, ..Input::sourced(file, &Text::default()) }
            }),
            Drawn::of((files.clone(), Drawn::chosen(SHELLS.to_vec()), 1..DEEPEST, Expression::strategy())).mapped(
                |(file, [open, close], depth, core)| {
                    Input::sourced(
                        file,
                        &Text::new(format!("fn deep() {{ {}{core}{} }}", open.repeat(depth), close.repeat(depth))),
                    )
                },
            ),
            Drawn::of((files, Drawn::chosen(LINKS.to_vec()), 1..LONGEST)).mapped(|(file, link, length)| {
                Input::sourced(file, &Text::new(format!("fn long() {{ x{} }}", link.repeat(length))))
            }),
        ])
    }

    fn placed(&self) -> Holding {
        let place = Location::from(PLACE);
        Holding::from(BTreeMap::from([
            (place.join(MANIFEST_FILE), self.manifest.clone()),
            (place.join(&self.file), self.source.clone()),
        ]))
    }

    fn checked(self) -> Result<Passed, Failed> {
        let files = self.placed();
        let root = Root::new(Location::from(PLACE));
        let lint = Lint::from_args(&[Argument::new(OsString::from(ROOT))]);
        let [once, again] = [lint.told(&files, &root)?, lint.told(&files, &root)?];
        Passed::equal(&once, &again)
    }
}

impl Syntax {
    fn list(each: Drawn<Text>) -> Drawn<Text> {
        each.many(LISTED).mapped(|parts| Syntax::joined(&parts, Between::Comma))
    }

    fn joined(parts: &[Text], between: Between) -> Text {
        Text::from(<&str>::from(between)).separating(parts)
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
    fn strategy() -> Drawn<Text> {
        Drawn::either(vec![picked!(LEAVES), Drawn::of("[a-z_][a-z0-9_]{0,8}x").mapped(Text::new)])
    }
}

impl Rule for Ty {
    fn strategy() -> Drawn<Text> {
        picked!(TYPES).nested(NESTING, |inner| {
            Drawn::either(vec![
                inner.clone().mapped(|ty| Text::new(format!("Vec<{ty}>"))),
                inner.clone().mapped(|ty| Text::new(format!("&mut {ty}"))),
                Syntax::list(inner).mapped(|tys| Text::new(format!("({tys})"))),
            ])
        })
    }
}

impl Rule for Expression {
    fn strategy() -> Drawn<Text> {
        Name::strategy().nested(NESTING, |inner| {
            let paired = || Drawn::of((inner.clone(), inner.clone()));
            Drawn::either(vec![
                Drawn::of((Name::strategy(), Syntax::list(inner.clone())))
                    .mapped(|(name, args)| Text::new(format!("{name}({args})"))),
                Drawn::of((inner.clone(), Name::strategy())).mapped(|(on, name)| Text::new(format!("{on}.{name}()"))),
                paired().mapped(|(test, then)| Text::new(format!("if {test} {{ {then} }} else {{ 0 }}"))),
                paired().mapped(|(on, arm)| Text::new(format!("match {on} {{ Some(v) if v => {arm}, _ => 0 }}"))),
                paired().mapped(|(over, body)| Text::new(format!("for i in {over} {{ {body}; }}"))),
                inner.clone().mapped(|value| Text::new(format!("|v: u8| {{ let y = {value}; y }}"))),
                inner.clone().mapped(|value| Text::new(format!("unsafe {{ {value}? }}"))),
                Syntax::list(inner).mapped(|args| Text::new(format!("vec![{args}]"))),
            ])
        })
    }
}

impl Rule for Function {
    fn strategy() -> Drawn<Text> {
        let statement = Drawn::either(vec![
            Expression::strategy().mapped(|value| Text::new(format!("{value};"))),
            Drawn::of((Name::strategy(), Expression::strategy()))
                .mapped(|(name, value)| Text::new(format!("let {name} = {value};"))),
        ]);
        let statements = statement.many(LISTED).mapped(|parts| Syntax::joined(&parts, Between::Space));
        let picked = Drawn::of((picked!(ATTRIBUTES), picked!(VISIBILITY)));
        Drawn::of((picked, Name::strategy(), Ty::strategy(), Ty::strategy(), statements)).mapped(
            |((attribute, vis), name, taken, given, body)| {
                Text::new(format!("{attribute} {vis}fn {name}<'a>(a: {taken}) -> {given} {{ {body} }}"))
            },
        )
    }
}

impl Rule for Item {
    fn strategy() -> Drawn<Text> {
        let declaration = Drawn::either(vec![
            Drawn::of((picked!(ATTRIBUTES), picked!(VISIBILITY), Name::strategy(), Ty::strategy())).mapped(
                |(attribute, vis, name, ty)| {
                    Text::new(format!("{attribute} {vis}struct {name}<'a> {{ {vis}field: {ty} }}"))
                },
            ),
            Drawn::of((Name::strategy(), Name::strategy(), Ty::strategy())).mapped(|(name, variant, ty)| {
                Text::new(format!("enum {name} {{ {variant}({ty}), Other {{ a: u8 }}, Unit }}"))
            }),
            Drawn::of((Name::strategy(), Ty::strategy(), Expression::strategy()))
                .mapped(|(name, ty, value)| Text::new(format!("pub const {name}: {ty} = {value};"))),
        ]);
        Drawn::either(vec![Function::strategy(), declaration, picked!(FLAT)]).nested(NESTING, |inner| {
            let items = inner.many(LISTED).mapped(|parts| Syntax::joined(&parts, Between::Line));
            let members = Function::strategy().many(LISTED).mapped(|parts| Syntax::joined(&parts, Between::Line));
            Drawn::either(vec![
                Drawn::of((Name::strategy(), items.clone()))
                    .mapped(|(name, body)| Text::new(format!("mod {name} {{ {body} }}"))),
                items.mapped(|body| Text::new(format!("#[cfg(test)] mod tests {{ use super::*; {body} }}"))),
                Drawn::of((Name::strategy(), Name::strategy(), members.clone()))
                    .mapped(|(ty, tr, body)| Text::new(format!("impl {tr} for {ty} {{ {body} }}"))),
                Drawn::of((Name::strategy(), members))
                    .mapped(|(name, body)| Text::new(format!("pub trait {name}: Sized {{ {body} }}"))),
            ])
        })
    }
}

impl Rule for File {
    fn strategy() -> Drawn<Text> {
        Item::strategy().many(ITEMS).mapped(|items| Syntax::joined(&items, Between::Line))
    }
}
