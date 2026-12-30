use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Line(usize);

impl Line {
    pub const FIRST: Line = Line(1);

    #[must_use]
    pub fn after(before: &str) -> Line {
        Line(before.matches('\n').count() + 1)
    }
}

impl From<usize> for Line {
    fn from(counted: usize) -> Line {
        Line(counted)
    }
}

impl fmt::Display for Line {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}
