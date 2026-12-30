use pipeline::Measure;

use crate::finding::Found;
use crate::hooks::{Descent, Hooks, Node};
use crate::lint::style;
use crate::model::{Arm, Constant, Expr, ExprKind, Literal, LiteralKind, Path, Pattern, PatternKind, Word};

#[derive(Debug, Default)]
pub(crate) struct DerivedTables {
    found: Vec<Found>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Variant {
    owner: String,
    name: Word,
}

#[derive(strum::Display, Clone, Copy, Debug)]
enum Kept {
    #[strum(to_string = "are paired with literals in a hand-kept table")]
    Table,
    #[strum(to_string = "are mapped to literals by a hand-kept match")]
    Match,
    #[strum(to_string = "are listed by hand in a constant")]
    Listing,
}

impl Variant {
    fn of(path: Path<'_>) -> Option<Variant> {
        let words = path.words();
        let (last, leading) = words.split_last().filter(|(_last, leading)| !leading.is_empty())?;
        let capital = last.to_string().chars().next().filter(char::is_ascii_uppercase);
        let owner = Vec::from_iter(leading.iter().map(Word::to_string)).join("::");
        capital.map(|_| Variant { owner, name: last.clone() })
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

    fn one_enum(variants: &[Variant]) -> Option<&Variant> {
        let first = variants.first()?;
        let shared = variants.iter().all(|variant| variant.owner == first.owner);
        let distinct =
            variants.iter().enumerate().all(|(at, variant)| variants.iter().take(at).all(|seen| seen != variant));
        (variants.len() > 1 && shared && distinct).then_some(first)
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

    fn flagged(at: Expr<'_>, variants: &[Variant], kept: Kept) -> Option<Found> {
        Variant::one_enum(variants)
            .map(|one| Found::at(at.line(), format_args!("{}'s variants {kept}", one.owner), DerivedTables::FIX))
    }
}

impl Hooks for DerivedTables {
    const READS: &'static [Node] = &[Node::Expr, Node::Constant];

    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        let found = match expr.kind() {
            ExprKind::Array(array) => {
                let entries: Option<Vec<Variant>> = array.iter().map(DerivedTables::entry).collect();
                entries.and_then(|variants| DerivedTables::flagged(expr, &variants, Kept::Table))
            }
            ExprKind::Match(matched) => {
                let arms: Option<Vec<Vec<Variant>>> = matched.arms().map(DerivedTables::arm).collect();
                arms.and_then(|variants| DerivedTables::flagged(expr, &variants.concat(), Kept::Match))
            }
            _ => None,
        };
        self.found.joining(Vec::from_iter(found));
        Descent::Into
    }

    fn constant(&mut self, constant: Constant<'_>) -> Descent {
        let value = constant.value();
        let listing: Option<Vec<Variant>> = match value.kind() {
            ExprKind::Array(array) => array.iter().map(Variant::named).collect(),
            _ => None,
        };
        let listed = listing.and_then(|variants| DerivedTables::flagged(value, &variants, Kept::Listing));
        self.found.joining(Vec::from_iter(listed));
        Descent::Into
    }
}

style!(DerivedTables);
