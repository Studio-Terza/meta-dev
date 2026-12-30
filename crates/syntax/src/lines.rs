use std::fmt;

use syn::spanned::Spanned;

pipeline::measured! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct Lines(usize);
}

impl Lines {
    pub(crate) const ONE: Lines = Lines(1);
    pub(crate) const PERCENT_OF_TESTS: usize = 18;
    const WHOLE: usize = 100;

    pub(crate) fn of(text: &str) -> Lines {
        Lines(text.matches('\n').count())
    }

    pub(crate) fn over(whole: &impl Spanned) -> Lines {
        let span = whole.span();
        Lines(span.end().line - span.start().line + 1)
    }

    pub(crate) fn any(self) -> Option<Lines> {
        Some(self).filter(|lines| lines.0 > 0)
    }

    pub(crate) fn crowding(self, all: Lines) -> Option<Lines> {
        Some(self).filter(|tests| tests.0 * Lines::WHOLE > all.0 * Lines::PERCENT_OF_TESTS)
    }
}

impl fmt::Display for Lines {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
