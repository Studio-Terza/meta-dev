use std::ops::RangeInclusive;

use claims::Line;
use number_ports::{Count, Ordinal};
use syn::spanned::Spanned;

pub(crate) trait Lined: Spanned {
    fn lines(&self) -> RangeInclusive<Line> {
        let span = self.span();
        let [first, last] = [span.start(), span.end()]
            .map(|at| Ordinal::try_from(Count::new(at.line)))
            .map(|at| Line::new(at.into_iter().next().unwrap_or_default()));
        first..=last
    }

    fn line(&self) -> Line {
        *self.lines().start()
    }
}

impl<Node: Spanned> Lined for Node {}
