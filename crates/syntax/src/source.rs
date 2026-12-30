use std::sync::Arc;

use file_ports::{Line, Location, Naming};
use invariants::Ignoring;
use rustc_lexer::{FrontmatterAllowed, TokenKind, strip_shebang, tokenize};

use crate::finding::{Findings, Found};
use crate::gate::Gate;
use crate::headline::Headline;
use crate::ignored::Ignored;
use crate::lines::Lines;
use crate::lints::NoComments;
use crate::workspace::{CrateKind, Package};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Shipped,
    Tests,
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ported {
    Package,
}

#[derive(Debug)]
struct Situated {
    kind: CrateKind,
}

#[derive(Clone, Debug)]
pub(crate) struct ModulePath {
    names: Vec<String>,
    gate: Gate,
}

#[derive(Debug)]
pub(crate) struct Source {
    real: Arc<Location>,
    shown: Arc<Location>,
    text: String,
    package: Arc<Package>,
    situated: Situated,
    module: ModulePath,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Lexed {
    line: Line,
    kind: TokenKind,
}

impl Lexed {
    pub(crate) fn comment(self) -> Option<Found> {
        let commented = matches!(self.kind, TokenKind::LineComment { .. } | TokenKind::BlockComment { .. });
        commented.then(|| Found::at(self.line, "comment", NoComments::FIX))
    }
}

impl Situated {
    fn of(package: &Package, real: &Location, fallback: CrateKind) -> Situated {
        Situated { kind: package.kind(real).unwrap_or(fallback) }
    }

    fn place(&self) -> Place {
        match self.kind {
            CrateKind::Library | CrateKind::Binary | CrateKind::Build => Place::Shipped,
            CrateKind::Tests => Place::Tests,
            CrateKind::Examples | CrateKind::Benches => Place::Elsewhere,
        }
    }
}

impl ModulePath {
    pub(crate) fn root() -> ModulePath {
        ModulePath { names: Vec::new(), gate: Gate::Entered }
    }

    pub(crate) fn child(&self, below: impl IntoIterator<Item = String>, gate: Gate) -> ModulePath {
        ModulePath { names: self.names.iter().cloned().chain(below).collect(), gate: self.gate.and(gate) }
    }
}

impl Source {
    const MODULE_FILE: &'static str = "mod.rs";

    pub(crate) fn new(
        package: Arc<Package>,
        real: Arc<Location>,
        shown: Arc<Location>,
        module: ModulePath,
        reached: CrateKind,
        text: String,
    ) -> Source {
        let situated = Situated::of(&package, &real, reached);
        Source { real, shown, text, package, situated, module }
    }

    pub(crate) fn findings(&self, headline: Headline, found: impl IntoIterator<Item = Found>) -> Findings {
        Findings::found(headline, &self.shown, found)
    }

    pub(crate) fn gate(&self) -> Gate {
        self.module.gate
    }

    pub(crate) fn parsed(&self) -> syn::Result<syn::File> {
        syn::parse_file(&self.text)
    }

    pub(crate) fn lines(&self) -> Lines {
        Lines::of(&self.text)
    }

    pub(crate) fn lexed(&self) -> impl Iterator<Item = Lexed> {
        let shebang = strip_shebang(&self.text).unwrap_or(0);
        let tokens = tokenize(self.text.get(shebang..).unwrap_or_default(), FrontmatterAllowed::Yes);
        tokens.scan((shebang, 1), |(offset, line), token| {
            let lexed = Lexed { line: Line::from(*line), kind: token.kind };
            let end = *offset + usize::try_from(token.len).ignoring(Ignored::BeyondRange)?;
            *line += self.text.get(*offset..end).map_or(0, |spelled| spelled.matches('\n').count());
            *offset = end;
            Some(lexed)
        })
    }

    pub(crate) fn packaged(&self, name: &str) -> Option<&Source> {
        self.package.named(name).map(|_package| self)
    }

    pub(crate) fn building(&self, variable: &str) -> Option<&Source> {
        self.package.building(variable).map(|_package| self)
    }

    pub(crate) fn claimed(&self) -> Option<Ported> {
        self.package.claimed()
    }

    pub(crate) fn place(&self) -> Place {
        self.situated.place()
    }

    pub(crate) fn landing(&self, reached: &Location) -> Place {
        let landed = self.real.parent().unwrap_or_default().join(reached.clone()).normalized();
        Situated::of(&self.package, &landed, self.situated.kind).place()
    }

    pub(crate) fn housing(&self, path: &Location) -> Option<&Source> {
        self.package.housing(path).map(|_package| self)
    }

    pub(crate) fn including(&self, inline: Option<&Location>, path: &Location) -> Option<&Source> {
        let folder = self.real.parent().unwrap_or_default();
        let module_file = self.real.name(Naming::Whole).filter(|name| *name == Location::from(Source::MODULE_FILE));
        let named = self.module.names.first().filter(|_name| module_file.is_none());
        let modules =
            named.and_then(|_name| self.real.name(Naming::Stem)).map_or(folder.clone(), |stem| folder.join(stem));
        let from = inline.map_or(folder, |names| modules.join(names.clone()));
        self.package.reaching(&from.join(path.clone())).map(|_package| self)
    }

    pub(crate) fn ported(&self) -> Option<Ported> {
        self.claimed().filter(|_claimed| self.place() == Place::Shipped)
    }
}
