use std::path::{Component, Path};

use invariants::Ignoring;
use syn::{Attribute, Expr, ExprLit, ItemMod, Lit, Macro};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::ignored::Ignored;
use crate::lint::{Lint, Reads};
use crate::source::{Place, Source};

#[derive(Debug)]
pub(crate) struct TestPaths {
    place: Place,
    from: Base,
    found: Vec<Found>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Base {
    file: usize,
    named: usize,
    inline: usize,
    current: usize,
}

impl TestPaths {
    const FIX: &'static str =
        "a test reads only its own crate: move a check of the repository to the CI job that owns it, or read a fixture";
    const MODULE_FILE: &'static str = "mod.rs";

    fn landed(base: usize, written: &str) -> Option<usize> {
        Path::new(written).components().try_fold(base, |depth, step| match step {
            Component::ParentDir => depth.checked_sub(1),
            Component::Normal(_) => depth.checked_add(1),
            Component::CurDir => Some(depth),
            Component::RootDir | Component::Prefix(_) => None,
        })
    }
}

impl Base {
    fn of(source: &Source) -> Base {
        let directory = source.real().parent().map(|parent| parent.strip_prefix(source.package().directory()));
        let file = directory
            .and_then(|inside| inside.ignoring(Ignored::Unhoused))
            .map_or(0, |inside| inside.components().count());
        let module_file = source.real().file_name().filter(|name| *name == TestPaths::MODULE_FILE);
        let root = source.module().names().first().map_or(Some(0), |_named| None);
        let named = module_file.map(|_file| 0).or(root).unwrap_or(1);
        Base { file, named, inline: 0, current: 0 }
    }

    fn attributed(self) -> usize {
        match self.inline {
            0 => self.file,
            nested => self.file + self.named + nested,
        }
    }
}

impl Hooks for TestPaths {
    fn expr(&mut self, expr: &Expr) -> Descent {
        let written = match expr {
            Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) => Some(text),
            _ => None,
        };
        let tested = written.filter(|_| self.place == Place::Tests);
        let leaving = tested.filter(|text| TestPaths::landed(self.from.current, &text.value()).is_none());
        self.found.extend(leaving.map(|text| {
            Found::spanned(text.span(), format_args!("test path {:?} leaves its crate", text.value()), TestPaths::FIX)
        }));
        Descent::Into
    }

    fn attribute(&mut self, _: &Attribute) -> Descent {
        self.from.current = self.from.attributed();
        Descent::Into
    }

    fn left_attribute(&mut self, _: &Attribute) {
        self.from.current = 0;
    }

    fn item_mod(&mut self, module: &ItemMod) -> Descent {
        self.from.inline += module.content.iter().count();
        Descent::Into
    }

    fn left_item_mod(&mut self, module: &ItemMod) {
        self.from.inline -= module.content.iter().count();
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for TestPaths {
    const HEADLINE: &'static str = "no test reads the workspace: a test path never climbs out of its crate";
    const READS: Reads = Reads::All;

    type Fact = Findings;

    fn new(source: &'file Source) -> TestPaths {
        TestPaths { place: source.place(), from: Base::of(source), found: Vec::new() }
    }

    fn fact(self, source: &'file Source) -> Findings {
        Findings::found(TestPaths::HEADLINE, source.shown(), self.found)
    }
}
