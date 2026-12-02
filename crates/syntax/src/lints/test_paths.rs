use std::collections::BTreeMap;
use std::iter;
use std::path::{Component, Path};

use invariants::Ignoring;
use syn::{
    Attribute, Expr, ExprCall, ExprLit, ExprMethodCall, ExprPath, ExprReference, ImplItemConst, ItemConst, ItemMod,
    Lit, LitStr, Macro, Meta, MetaNameValue,
};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::ignored::Ignored;
use crate::lint::{Lint, Reads};
use crate::source::{Place, Source};

#[derive(Debug)]
pub(crate) struct TestPaths {
    place: Place,
    from: Base,
    consts: BTreeMap<String, LitStr>,
    named: Vec<String>,
    found: Vec<Found>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Base {
    file: usize,
    named: usize,
    inline: usize,
}

impl TestPaths {
    const FIX: &'static str =
        "a test reads only its own crate: move a check of the repository to the CI job that owns it, or read a fixture";
    const MODULE_FILE: &'static str = "mod.rs";
    const PATH_ATTRIBUTE: &'static str = "path";
    const JOIN: &'static str = "join";
    const FILES: &'static str = "fs";
    const CALLED: [[&'static str; 2]; 3] = [["Path", "new"], ["PathBuf", "from"], ["Golden", "at"]];

    fn landed(base: usize, written: &str) -> Option<usize> {
        Path::new(written).components().try_fold(base, |depth, step| match step {
            Component::ParentDir => depth.checked_sub(1),
            Component::Normal(_) => depth.checked_add(1),
            Component::CurDir => Some(depth),
            Component::RootDir | Component::Prefix(_) => None,
        })
    }

    fn judged(&mut self, base: usize, text: &LitStr) {
        self.found.extend(TestPaths::leaving(base, text));
    }

    fn leaving(base: usize, text: &LitStr) -> Option<Found> {
        let leaving = Some(text).filter(|written| TestPaths::landed(base, &written.value()).is_none());
        leaving.map(|written| {
            Found::spanned(
                written.span(),
                format_args!("test path {:?} leaves its crate", written.value()),
                TestPaths::FIX,
            )
        })
    }

    fn argued(&mut self, argument: &Expr) {
        let peeled = iter::successors(Some(argument), |layer| match layer {
            Expr::Reference(ExprReference { expr, .. }) => Some(&**expr),
            _ => None,
        });
        match peeled.last() {
            Some(Expr::Lit(ExprLit { lit: Lit::Str(text), .. })) => self.judged(0, text),
            Some(Expr::Path(ExprPath { path, .. })) => {
                self.named.extend(path.segments.last().map(|last| last.ident.to_string()));
            }
            _ => {}
        }
    }

    fn entry(expr: &Expr) -> Option<Vec<&Expr>> {
        match expr {
            Expr::Call(ExprCall { func, args, .. }) => {
                let named = match &**func {
                    Expr::Path(ExprPath { path, .. }) => {
                        Some(path.segments.iter().map(|segment| segment.ident.to_string()).collect::<Vec<String>>())
                    }
                    _ => None,
                };
                let called = named.filter(|segments| {
                    let tail: Vec<&str> = segments.iter().rev().take(2).rev().map(String::as_str).collect();
                    let filed = segments.iter().rev().nth(1).is_some_and(|module| module == TestPaths::FILES);
                    filed || TestPaths::CALLED.iter().any(|entry| entry.as_slice() == tail.as_slice())
                });
                called.map(|_called| args.iter().collect())
            }
            Expr::MethodCall(ExprMethodCall { method, args, .. }) => {
                (method == TestPaths::JOIN).then(|| args.iter().collect())
            }
            _ => None,
        }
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
        Base { file, named, inline: 0 }
    }

    fn attributed(self) -> usize {
        match self.inline {
            0 => self.file,
            nested => self.file + self.named + nested,
        }
    }
}

#[derive::hooked]
impl Hooks for TestPaths {
    fn expr(&mut self, expr: &Expr) -> Descent {
        let entered = TestPaths::entry(expr).filter(|_| self.place == Place::Tests);
        entered.into_iter().flatten().for_each(|argument| self.argued(argument));
        Descent::Into
    }

    fn attribute(&mut self, attribute: &Attribute) -> Descent {
        let written =
            match &attribute.meta {
                Meta::NameValue(MetaNameValue {
                    path, value: Expr::Lit(ExprLit { lit: Lit::Str(text), .. }), ..
                }) if path.is_ident(TestPaths::PATH_ATTRIBUTE) => Some(text),
                Meta::NameValue(_) | Meta::Path(_) | Meta::List(_) => None,
            };
        let tested = written.filter(|_| self.place == Place::Tests);
        let base = self.from.attributed();
        self.found.extend(tested.and_then(|text| TestPaths::leaving(base, text)));
        Descent::Over
    }

    fn item_const(&mut self, item: &ItemConst) -> Descent {
        self.consts.extend(TestPaths::literal(&item.expr).map(|text| (item.ident.to_string(), text.clone())));
        Descent::Into
    }

    fn impl_item_const(&mut self, item: &ImplItemConst) -> Descent {
        self.consts.extend(TestPaths::literal(&item.expr).map(|text| (item.ident.to_string(), text.clone())));
        Descent::Into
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

impl TestPaths {
    fn literal(expr: &Expr) -> Option<&LitStr> {
        match expr {
            Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) => Some(text),
            _ => None,
        }
    }
}

impl<'file> Lint<'file> for TestPaths {
    const HEADLINE: &'static str = "no test reads the workspace: a test path never climbs out of its crate";
    const READS: Reads = Reads::All;

    type Fact = Findings;

    fn new(source: &'file Source) -> TestPaths {
        TestPaths {
            place: source.place(),
            from: Base::of(source),
            consts: BTreeMap::new(),
            named: Vec::new(),
            found: Vec::new(),
        }
    }

    fn fact(mut self, source: &'file Source) -> Findings {
        let consts = &self.consts;
        let named = self.named.iter().filter_map(|name| consts.get(name));
        let leaving: Vec<Found> = named.filter_map(|text| TestPaths::leaving(0, text)).collect();
        self.found.extend(leaving);
        Findings::found(TestPaths::HEADLINE, source.shown(), self.found)
    }
}
