use std::collections::BTreeSet;
use std::iter;

use pipeline::{Stepping, Walk};

use crate::{Location, Part};

#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(from = "Location")]
pub struct Pattern(Location);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Whole,
    Broken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Glyph {
    Any,
    Letter(char),
}

#[derive(Debug)]
struct Matching<'pattern>(BTreeSet<&'pattern [Glyph]>);

impl Pattern {
    #[must_use]
    pub fn fit(&self, path: &Location) -> Fit {
        let found: Vec<Part> = path.components().collect();
        let wanted: Vec<Part> = self.0.components().filter(|part| matches!(part, Part::Named(_))).collect();
        let fitting = wanted.len() == found.len()
            && wanted.iter().zip(&found).all(|(expected, part)| Matching::parted(expected, part) == Fit::Whole);
        if fitting { Fit::Whole } else { Fit::Broken }
    }
}

impl Matching<'_> {
    fn parted(pattern: &Part, text: &Part) -> Fit {
        let [wanted, found] =
            [pattern, text].map(|part| part.to_string().chars().map(Glyph::from).collect::<Vec<Glyph>>());
        let reached = Walk::stepped(Matching::from_iter([wanted.as_slice()]), found);
        if reached.0.iter().any(|rest| rest.is_empty()) { Fit::Whole } else { Fit::Broken }
    }
}

impl From<Location> for Pattern {
    fn from(spelled: Location) -> Pattern {
        Pattern(spelled)
    }
}

impl From<char> for Glyph {
    fn from(letter: char) -> Glyph {
        if letter == '*' { Glyph::Any } else { Glyph::Letter(letter) }
    }
}

impl<'pattern> FromIterator<&'pattern [Glyph]> for Matching<'pattern> {
    fn from_iter<Rests: IntoIterator<Item = &'pattern [Glyph]>>(rests: Rests) -> Matching<'pattern> {
        let widened = rests.into_iter().flat_map(|rest| {
            iter::successors(Some(rest), |unmatched| match unmatched {
                [Glyph::Any, tail @ ..] => Some(tail),
                [Glyph::Letter(_), ..] | [] => None,
            })
        });
        Matching(widened.collect())
    }
}

impl<'pattern> Stepping for Matching<'pattern> {
    type Item = Glyph;

    fn stepped(self, letter: Glyph) -> Matching<'pattern> {
        let stepped = self.0.into_iter().filter_map(|rest| match rest.split_first()? {
            (Glyph::Any, _tail) => Some(rest),
            (expected @ Glyph::Letter(_), tail) => (*expected == letter).then_some(tail),
        });
        stepped.collect()
    }
}
