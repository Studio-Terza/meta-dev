use syn::spanned::Spanned;
use syn::{Arm, Expr, ExprLit, ImplItemConst, ItemConst, Lit, Pat, Path};

use crate::finding::Found;
use crate::hooks::{Descent, Hooks};
use crate::lint::style;

#[derive(Debug, Default)]
pub(crate) struct DerivedTables {
    found: Vec<Found>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Variant {
    owner: String,
    name: String,
}

impl Variant {
    fn of(path: &Path) -> Option<Variant> {
        let (last, owner) = path.segments.iter().collect::<Vec<_>>().split_last().map(|(final_segment, leading)| {
            let spelled: Vec<String> = leading.iter().map(|segment| segment.ident.to_string()).collect();
            (final_segment.ident.to_string(), spelled.join("::"))
        })?;
        let capital = last.chars().next().filter(char::is_ascii_uppercase);
        capital.filter(|_| !owner.is_empty()).map(|_| Variant { owner, name: last })
    }

    fn named(expr: &Expr) -> Option<Variant> {
        match expr {
            Expr::Path(path) => Variant::of(&path.path),
            _ => None,
        }
    }

    fn matched(pat: &Pat) -> Option<Vec<Variant>> {
        match pat {
            Pat::Path(path) => Variant::of(&path.path).map(|variant| vec![variant]),
            Pat::Or(alternatives) => alternatives
                .cases
                .iter()
                .map(Variant::matched)
                .collect::<Option<Vec<_>>>()
                .map(|nested| nested.into_iter().flatten().collect()),
            _ => None,
        }
    }

    fn one_enum(variants: &[Variant]) -> Option<&str> {
        let first = variants.first()?;
        let shared = variants.iter().all(|variant| variant.owner == first.owner);
        let distinct =
            variants.iter().enumerate().all(|(at, variant)| variants.iter().take(at).all(|seen| seen != variant));
        (variants.len() > 1 && shared && distinct).then_some(first.owner.as_str())
    }
}

impl DerivedTables {
    const FIX: &'static str = "derive it: strum's VariantArray, Display, EnumString or IntoStaticStr on the enum";

    fn spelled(expr: &Expr) -> Option<&ExprLit> {
        match expr {
            Expr::Lit(literal) => Some(literal).filter(|spelling| !matches!(spelling.lit, Lit::Bool(_))),
            _ => None,
        }
    }

    fn paired<'expr>(entry: impl Iterator<Item = &'expr Expr>) -> Option<Variant> {
        let values: Vec<&Expr> = entry.collect();
        let variants: Vec<Variant> = values.iter().filter_map(|value| Variant::named(value)).collect();
        let spelled = values.iter().filter_map(|value| DerivedTables::spelled(value)).count();
        let whole = variants.len() == 1 && spelled + 1 == values.len();
        variants.into_iter().next().filter(|_| whole)
    }

    fn entry(expr: &Expr) -> Option<Variant> {
        match expr {
            Expr::Tuple(tuple) => DerivedTables::paired(tuple.elems.iter()),
            Expr::Struct(built) => DerivedTables::paired(built.fields.iter().map(|field| &field.expr)),
            _ => None,
        }
    }

    fn arm(arm: &Arm) -> Option<Vec<Variant>> {
        let unguarded = Some(arm).filter(|candidate| candidate.guard.is_none());
        unguarded.and_then(|plain| DerivedTables::spelled(&plain.body)).and_then(|_spelling| Variant::matched(&arm.pat))
    }

    fn kept(expr: &Expr) -> Option<Found> {
        let (variants, shape): (Option<Vec<Variant>>, &str) = match expr {
            Expr::Array(array) => (
                array.elems.iter().map(DerivedTables::entry).collect(),
                "are paired with literals in a hand-kept table",
            ),
            Expr::Match(matched) => {
                let arms: Option<Vec<Vec<Variant>>> = matched.arms.iter().map(DerivedTables::arm).collect();
                (arms.map(|each| each.into_iter().flatten().collect()), "are mapped to literals by a hand-kept match")
            }
            _ => (None, ""),
        };
        DerivedTables::flagged(expr, variants.as_deref(), shape)
    }

    fn listed(expr: &Expr) -> Option<Found> {
        let listing: Option<Vec<Variant>> = match expr {
            Expr::Array(array) => array.elems.iter().map(Variant::named).collect(),
            _ => None,
        };
        DerivedTables::flagged(expr, listing.as_deref(), "are listed by hand in a constant")
    }

    fn flagged(at: &Expr, variants: Option<&[Variant]>, shape: &str) -> Option<Found> {
        variants
            .and_then(Variant::one_enum)
            .map(|named| Found::spanned(at.span(), format_args!("{named}'s variants {shape}"), DerivedTables::FIX))
    }
}

impl Hooks for DerivedTables {
    fn expr(&mut self, expr: &Expr) -> Descent {
        self.found.extend(DerivedTables::kept(expr));
        Descent::Into
    }

    fn item_const(&mut self, item: &ItemConst) -> Descent {
        self.found.extend(DerivedTables::listed(&item.expr));
        Descent::Into
    }

    fn impl_item_const(&mut self, item: &ImplItemConst) -> Descent {
        self.found.extend(DerivedTables::listed(&item.expr));
        Descent::Into
    }
}

style!(
    DerivedTables,
    Every,
    "derived variant tables: a list or map of one enum's variants is derived, never kept by hand beside the enum"
);
