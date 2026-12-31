use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, Macro, Path, UseRename};

use crate::braces::Braces;
use crate::file::Place;
use crate::lints::{Lint, Search};
use crate::metadata::Charter;

#[derive(Debug)]
pub(crate) struct ProcessStarters;

impl Lint for ProcessStarters {
    const HEADLINE: &'static str = "only ports start processes: a crate whose [package.metadata.port.owns] says what it claims, and a test its own program";
}

impl Search<'_, ProcessStarters> {
    fn built(&self, call: &ExprCall) -> Option<Place> {
        let own = call.args.iter().any(|given| match given {
            Expr::Macro(read) => {
                read.mac.path.is_ident("env") && read.mac.tokens.to_string().contains("CARGO_BIN_EXE_")
            }
            _ => false,
        });
        Some(self.file.place()).filter(|place| own && *place == Place::Tests)
    }
}

impl<'ast> Visit<'ast> for Search<'_, ProcessStarters> {
    fn visit_path(&mut self, path: &'ast Path) {
        let starting = path.segments.iter().rev().map(|segment| &segment.ident).take(2).eq(["new", "Command"]);
        let ported = self.file.charter() == Charter::Port && self.file.place() == Place::Shipped;
        self.note((starting && !ported).then_some(path), "starts a std::process::Command");
        visit::visit_path(self, path);
    }

    fn visit_use_rename(&mut self, renamed: &'ast UseRename) {
        self.note(Some(&renamed.ident).filter(|name| *name == "Command"), "hides a std::process::Command");
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        match self.built(call) {
            Some(_own) => {}
            None => visit::visit_expr_call(self, call),
        }
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
