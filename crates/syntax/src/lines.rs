use std::fmt;

use pipeline::{Count, Measure};
use syn::spanned::Spanned;

pipeline::measured! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct Lines(Count);
}

impl Lines {
    pub(crate) const ONE: Lines = Lines(Count::ONE);
    pub(crate) const PERCENT_OF_TESTS: usize = 18;
    const WHOLE: usize = 100;

    pub(crate) fn of(text: &str) -> Lines {
        Lines(Count::of(text.matches('\n')))
    }

    pub(crate) fn over(whole: &impl Spanned) -> Lines {
        let span = whole.span();
        Lines(Count::of(span.start().line..=span.end().line))
    }

    pub(crate) fn crowding(self, all: Lines) -> Option<Lines> {
        let most = Count::total([all.0; Lines::PERCENT_OF_TESTS]);
        Some(self).filter(|tests| Count::total([tests.0; Lines::WHOLE]) > most)
    }
}

impl fmt::Display for Lines {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
