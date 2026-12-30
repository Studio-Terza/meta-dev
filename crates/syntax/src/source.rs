use std::sync::Arc;

use file_ports::{Location, Naming};
use invariants::Ignoring;
use rustc_lexer::{FrontmatterAllowed, TokenKind, strip_shebang, tokenize};

use crate::finding::{Findings, Found};
use crate::gate::Gate;
use crate::ignored::Ignored;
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
    line: usize,
    kind: TokenKind,
}

impl Lexed {
    pub(crate) fn comment(self, fix: &'static str) -> Option<Found> {
        let commented = matches!(self.kind, TokenKind::LineComment { .. } | TokenKind::BlockComment { .. });
        commented.then(|| Found::at(self.line, "comment", fix))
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

    pub(crate) fn findings(&self, headline: &'static str, found: impl IntoIterator<Item = Found>) -> Findings {
        Findings::found(headline, &self.shown, found)
    }

    pub(crate) fn gate(&self) -> Gate {
        self.module.gate
    }

    pub(crate) fn parsed(&self) -> syn::Result<syn::File> {
        syn::parse_file(&self.text)
    }

    pub(crate) fn lines(&self) -> usize {
        self.text.bytes().filter(|byte| *byte == b'\n').count()
    }

    pub(crate) fn lexed(&self) -> impl Iterator<Item = Lexed> {
        let shebang = strip_shebang(&self.text).unwrap_or(0);
        let tokens = tokenize(self.text.get(shebang..).unwrap_or_default(), FrontmatterAllowed::Yes);
        tokens.scan((shebang, 1), |(offset, line), token| {
            let lexed = Lexed { line: *line, kind: token.kind };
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

    pub(crate) fn depth(&self) -> usize {
        self.package.depth(&self.real)
    }

    pub(crate) fn nested(&self) -> usize {
        let module_file = self.real.name(Naming::Whole).filter(|name| *name == Source::MODULE_FILE);
        match (module_file, self.module.names.first()) {
            (Some(_), _) | (None, None) => 0,
            (None, Some(_)) => 1,
        }
    }

    pub(crate) fn ported(&self) -> Option<Ported> {
        self.claimed().filter(|_claimed| self.place() == Place::Shipped)
    }
}
