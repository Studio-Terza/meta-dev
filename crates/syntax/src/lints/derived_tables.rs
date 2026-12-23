use pipeline::Gathered;

use crate::finding::Found;
use crate::hooks::{Descent, Hooks};
use crate::lint::style;
use crate::model::{Arm, Constant, Expr, ExprKind, Literal, LiteralKind, Path, Pattern, PatternKind};
use crate::named::Named;

#[derive(Debug, Default)]
pub(crate) struct DerivedTables {
    found: Gathered<Found>,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Kept {
    #[strum(
        to_string = "{0}'s variants are paired with literals in a hand-kept table",
        message = "derive it: strum's VariantArray, Display, EnumString or IntoStaticStr on the enum"
    )]
    Paired(String),
    #[strum(
        to_string = "{0}'s variants are mapped to literals by a hand-kept match",
        message = "derive it: strum's VariantArray, Display, EnumString or IntoStaticStr on the enum"
    )]
    Mapped(String),
    #[strum(
        to_string = "{0}'s variants are listed by hand in a constant",
        message = "derive it: strum's VariantArray, Display, EnumString or IntoStaticStr on the enum"
    )]
    Listed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Variant {
    owner: Vec<Named>,
    name: Named,
}

impl Variant {
    fn of(path: Path<'_>) -> Option<Variant> {
        let spelled = path.spelled();
        let (name, owner) = spelled.split_last()?;
        let capital = name.read().chars().next().filter(char::is_ascii_uppercase);
        capital.filter(|_| !owner.is_empty()).map(|_| Variant { owner: owner.to_vec(), name: name.clone() })
    }

    fn owned(&self) -> String {
        self.owner.iter().map(Named::read).collect::<Vec<&str>>().join("::")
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
            PatternKind::Other => None,
        }
    }

    fn one_enum(variants: &[Variant]) -> Option<String> {
        let first = variants.first()?;
        let shared = variants.iter().all(|variant| variant.owner == first.owner);
        let distinct =
            variants.iter().enumerate().all(|(at, variant)| variants.iter().take(at).all(|seen| seen != variant));
        (variants.len() > 1 && shared && distinct).then(|| first.owned())
    }
}

impl DerivedTables {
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
}

impl Hooks for DerivedTables {
    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        let kept = match expr.kind() {
            ExprKind::Array(array) => {
                let paired: Option<Vec<Variant>> = array.iter().map(DerivedTables::entry).collect();
                paired.and_then(|variants| Variant::one_enum(&variants)).map(Kept::Paired)
            }
            ExprKind::Match(matched) => {
                let arms: Option<Vec<Vec<Variant>>> = matched.arms().map(DerivedTables::arm).collect();
                arms.and_then(|variants| Variant::one_enum(&variants.concat())).map(Kept::Mapped)
            }
            _ => None,
        };
        self.found.gathering(Vec::from_iter(kept.map(|table| expr.line().found(&table))));
        Descent::Into
    }

    fn constant(&mut self, constant: Constant<'_>) -> Descent {
        let value = constant.value();
        let listing: Option<Vec<Variant>> = match value.kind() {
            ExprKind::Array(array) => array.iter().map(Variant::named).collect(),
            _ => None,
        };
        let listed = listing.and_then(|variants| Variant::one_enum(&variants)).map(Kept::Listed);
        self.found.gathering(Vec::from_iter(listed.map(|table| value.line().found(&table))));
        Descent::Into
    }
}

style!(DerivedTables);
