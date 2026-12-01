use std::collections::BTreeSet;
use std::fmt;
use std::io::{self, Write};
use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::Arc;

use pipeline::Measure;
use proc_macro2::Span;

use crate::told::Told;

#[derive(Debug)]
pub(crate) struct Found {
    line: usize,
    problem: String,
    fix: &'static str,
}

impl Found {
    pub(crate) fn at(line: usize, problem: impl fmt::Display, fix: &'static str) -> Found {
        Found { line, problem: problem.to_string(), fix }
    }

    pub(crate) fn spanned(span: Span, problem: impl fmt::Display, fix: &'static str) -> Found {
        Found::at(span.start().line, problem, fix)
    }

    pub(crate) fn in_file(self, headline: &'static str, path: &Arc<Path>) -> Finding {
        Finding { headline, path: Arc::clone(path), found: self }
    }
}

#[derive(Debug)]
pub(crate) struct Finding {
    headline: &'static str,
    path: Arc<Path>,
    found: Found,
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct Findings(Vec<Finding>);
}

impl Findings {
    pub(crate) fn found(headline: &'static str, path: &Arc<Path>, found: Vec<Found>) -> Findings {
        Findings(found.into_iter().map(|each| each.in_file(headline, path)).collect())
    }

    pub(crate) fn first(&self) -> Option<&Finding> {
        self.0.first()
    }

    pub(crate) fn flagging(&self, place: &Path, spans: Option<&[RangeInclusive<usize>]>) -> BTreeSet<&'static str> {
        let within = |line: usize| spans.is_none_or(|item| item.iter().any(|span| span.contains(&line)));
        let flagging = self.0.iter().filter(|finding| finding.path.starts_with(place) && within(finding.found.line));
        flagging.map(|finding| finding.headline).collect()
    }

    pub(crate) fn written(mut self, headlines: &[&'static str], err: &mut impl Write) -> io::Result<Told> {
        let rank = |finding: &Finding| headlines.iter().position(|headline| *headline == finding.headline);
        self.0.sort_by(|earlier, later| {
            (rank(earlier), &earlier.path, earlier.found.line).cmp(&(rank(later), &later.path, later.found.line))
        });
        self.0.chunk_by(|earlier, later| earlier.headline == later.headline).try_fold(Told::default(), |told, group| {
            let headed = group
                .first()
                .map_or(Ok(Told::default()), |leading| writeln!(err, "{}:", leading.headline).map(|()| Told::line()))?;
            group.iter().try_fold(told.joined(headed), |listed, finding| {
                let Found { line, problem, fix } = &finding.found;
                writeln!(err, "{}:{line}: {problem}; {fix}", finding.path.display())
                    .map(|()| listed.joined(Told::line()))
            })
        })
    }
}

impl From<Vec<Finding>> for Findings {
    fn from(found: Vec<Finding>) -> Findings {
        Findings(found)
    }
}

impl IntoIterator for Findings {
    type Item = Finding;
    type IntoIter = std::vec::IntoIter<Finding>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
