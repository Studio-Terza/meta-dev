use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, reads};
use crate::lint::style;
use crate::model::{Arm, Constant, Expr, ExprKind, Literal, LiteralKind, Path, Pattern, PatternKind};

#[derive(Debug, Default)]
pub(crate) struct DerivedTables {
    found: Gathered<Found>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Variant {
    owner: String,
    name: String,
}

impl Variant {
    fn of(path: Path<'_>) -> Option<Variant> {
        let spelled = path.spelled();
        let (last, owner) = spelled.split_last().map(|(last, leading)| (last.clone(), leading.join("::")))?;
        let capital = last.chars().next().filter(char::is_ascii_uppercase);
        capital.filter(|_| !owner.is_empty()).map(|_| Variant { owner, name: last })
    }

    fn named(expr: Expr<'_>) -> Option<Variant> {
        match expr.kind() {
            ExprKind::Path(path) => Variant::of(path),
            _ => None,
        }
    }

    fn matched(pattern: Pattern<'_>) -> Option<Vec<Variant>> {
        match pattern.kind() {
            PatternKind::Path(path) => Variant::of(path).map(|variant| vec![variant]),
            PatternKind::Or(alternatives) => alternatives
                .iter()
                .map(Variant::matched)
                .collect::<Option<Vec<_>>>()
                .map(|nested| nested.into_iter().flatten().collect()),
            PatternKind::Binding(_) | PatternKind::Other => None,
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

    fn spelled(expr: Expr<'_>) -> Option<Literal<'_>> {
        match expr.kind() {
            ExprKind::Lit(literal) => Some(literal).filter(|spelling| !matches!(spelling.kind(), LiteralKind::Flag)),
            _ => None,
        }
    }

    fn paired<'expr>(entry: impl Iterator<Item = Expr<'expr>>) -> Option<Variant> {
        let values: Vec<Expr<'expr>> = entry.collect();
        let variants: Vec<Variant> = values.iter().filter_map(|value| Variant::named(*value)).collect();
        let spelled = values.iter().filter_map(|value| DerivedTables::spelled(*value)).count();
        let whole = variants.len() == 1 && spelled + 1 == values.len();
        variants.into_iter().next().filter(|_| whole)
    }

    fn entry(expr: Expr<'_>) -> Option<Variant> {
        match expr.kind() {
            ExprKind::Tuple(tuple) => DerivedTables::paired(tuple.iter()),
            ExprKind::Struct(built) => DerivedTables::paired(built.values()),
            _ => None,
        }
    }

    fn arm(arm: Arm<'_>) -> Option<Vec<Variant>> {
        let unguarded = Some(arm).filter(|candidate| candidate.guard().is_none());
        unguarded.and_then(|plain| DerivedTables::spelled(plain.body())).and_then(|_| Variant::matched(arm.pattern()))
    }

    fn flagged(at: Expr<'_>, variants: Option<&[Variant]>, shape: &str) -> Option<Found> {
        variants
            .and_then(Variant::one_enum)
            .map(|named| Found::at(at.line(), format_args!("{named}'s variants {shape}"), DerivedTables::FIX))
    }
}

reads! {
    impl Hooks for DerivedTables {
        fn expr(&mut self, expr: Expr<'_>) -> Descent {
            let (variants, shape): (Option<Vec<Variant>>, &str) = match expr.kind() {
                ExprKind::Array(array) => {
                    (array.iter().map(DerivedTables::entry).collect(), "are paired with literals in a hand-kept table")
                }
                ExprKind::Match(matched) => {
                    let arms: Option<Vec<Vec<Variant>>> = matched.arms().map(DerivedTables::arm).collect();
                    (
                        arms.map(|each| each.into_iter().flatten().collect()),
                        "are mapped to literals by a hand-kept match",
                    )
                }
                _ => (None, ""),
            };
            self.found.gathering(Vec::from_iter(DerivedTables::flagged(expr, variants.as_deref(), shape)));
            Descent::Into
        }

        fn constant(&mut self, constant: Constant<'_>) -> Descent {
            let value = constant.value();
            let listing: Option<Vec<Variant>> = match value.kind() {
                ExprKind::Array(array) => array.iter().map(Variant::named).collect(),
                _ => None,
            };
            let listed = DerivedTables::flagged(value, listing.as_deref(), "are listed by hand in a constant");
            self.found.gathering(Vec::from_iter(listed));
            Descent::Into
        }
    }
}

style!(
    DerivedTables,
    "derived variant tables: a list or map of one enum's variants is derived, never kept by hand beside the enum"
);
