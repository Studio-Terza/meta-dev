use std::collections::BTreeSet;

use syn::visit::{self, Visit};
use syn::{Expr, ExprArray, ExprLit, ExprMatch, Ident, ImplItemConst, ItemConst, Lit, Macro, Pat, Path};

use crate::braces::Braces;
use crate::lints::{Lint, Search};

#[derive(Debug)]
pub(crate) struct DerivedTables;

impl Lint for DerivedTables {
    const HEADLINE: &'static str = "a list or map of one enum's variants is derived, never kept by hand beside the enum: strum's VariantArray, Display, EnumString or IntoStaticStr";
}

impl DerivedTables {
    fn variant(path: &Path) -> Option<&Path> {
        let last = path.segments.last().filter(|_| path.segments.len() > 1)?;
        last.ident.to_string().chars().next().filter(char::is_ascii_uppercase).map(|_| path)
    }

    fn named(value: &Expr) -> Option<&Path> {
        let Expr::Path(named) = value else { return None };
        DerivedTables::variant(&named.path)
    }

    fn literal(value: &Expr) -> Option<&Lit> {
        let Expr::Lit(ExprLit { lit, .. }) = value else { return None };
        Some(lit).filter(|held| !matches!(held, Lit::Bool(_)))
    }

    fn paired(entry: &Expr) -> Option<&Path> {
        let values: Vec<&Expr> = match entry {
            Expr::Tuple(tuple) => tuple.elems.iter().collect(),
            Expr::Struct(built) => built.fields.iter().map(|field| &field.expr).collect(),
            _ => return None,
        };
        let spelled = values.iter().filter(|value| DerivedTables::literal(value).is_some()).count();
        values.iter().find_map(|value| DerivedTables::named(value)).filter(|_| spelled + 1 == values.len())
    }

    fn matched(pattern: &Pat) -> Option<Vec<&Path>> {
        match pattern {
            Pat::Path(path) => Some(vec![DerivedTables::variant(&path.path)?]),
            Pat::Or(either) => {
                Some(either.cases.iter().map(DerivedTables::matched).collect::<Option<Vec<_>>>()?.concat())
            }
            _ => None,
        }
    }

    fn table<'node>(at: &'node Expr, variants: Option<Vec<&Path>>) -> Option<&'node Expr> {
        let spelled = variants?.into_iter().map(|path| path.segments.iter().map(|segment| &segment.ident).collect());
        let names: Vec<Vec<&Ident>> = spelled.collect();
        let owners: BTreeSet<&[&Ident]> = names.iter().filter_map(|name| Some(name.split_last()?.1)).collect();
        let distinct: BTreeSet<&Vec<&Ident>> = names.iter().collect();
        (names.len() > 1 && owners.len() == 1 && distinct.len() == names.len()).then_some(at)
    }
}

impl Search<'_, DerivedTables> {
    fn listed(&mut self, value: &Expr) {
        let Expr::Array(ExprArray { elems, .. }) = value else { return };
        let listed = DerivedTables::table(value, elems.iter().map(DerivedTables::named).collect());
        self.note(listed, "an enum's variants are listed by hand in a constant");
    }
}

impl<'ast> Visit<'ast> for Search<'_, DerivedTables> {
    fn visit_expr(&mut self, value: &'ast Expr) {
        let variants = match value {
            Expr::Array(array) => array.elems.iter().map(DerivedTables::paired).collect(),
            Expr::Match(ExprMatch { arms, .. }) => {
                let spelled = arms.iter().map(|arm| {
                    DerivedTables::literal(&arm.body).filter(|_| arm.guard.is_none())?;
                    DerivedTables::matched(&arm.pat)
                });
                spelled.collect::<Option<Vec<_>>>().map(|each| each.concat())
            }
            _ => None,
        };
        self.note(DerivedTables::table(value, variants), "an enum's variants are paired with literals by hand");
        visit::visit_expr(self, value);
    }

    fn visit_item_const(&mut self, constant: &'ast ItemConst) {
        self.listed(&constant.expr);
        visit::visit_item_const(self, constant);
    }

    fn visit_impl_item_const(&mut self, constant: &'ast ImplItemConst) {
        self.listed(&constant.expr);
        visit::visit_impl_item_const(self, constant);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        Braces::walk(invocation, self);
    }
}
