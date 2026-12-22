use std::collections::BTreeSet;
use std::fmt;
use std::io::{self, Write};
use std::ops::RangeInclusive;
use std::sync::Arc;

use file_ports::Location;

use pipeline::Measure;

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

    pub(crate) fn in_file(self, headline: &'static str, path: &Arc<Location>) -> Finding {
        Finding { headline, path: Arc::clone(path), found: self }
    }
}

#[derive(Debug)]
pub(crate) struct Finding {
    headline: &'static str,
    path: Arc<Location>,
    found: Found,
}

#[derive(newtype_derive::Measure, Debug, Default)]
pub(crate) struct Findings(Vec<Finding>);

impl Findings {
    pub(crate) fn found(
        headline: &'static str,
        path: &Arc<Location>,
        found: impl IntoIterator<Item = Found>,
    ) -> Findings {
        Findings(found.into_iter().map(|each| each.in_file(headline, path)).collect())
    }

    pub(crate) fn held(found: impl IntoIterator<Item = Finding>) -> Findings {
        Findings(found.into_iter().collect())
    }

    pub(crate) fn flagging(&self, place: &Location, spans: Option<&[RangeInclusive<usize>]>) -> BTreeSet<&'static str> {
        let within = |line: usize| spans.is_none_or(|item| item.iter().any(|span| span.contains(&line)));
        let flagging =
            self.0.iter().filter(|finding| finding.path.under(place).is_some() && within(finding.found.line));
        flagging.map(|finding| finding.headline).collect()
    }

    pub(crate) fn written(mut self, headlines: &[&'static str], err: &mut impl Write) -> io::Result<Told> {
        let rank = |finding: &Finding| headlines.iter().position(|headline| *headline == finding.headline);
        self.0.sort_by(|earlier, later| {
            (rank(earlier), &earlier.path, earlier.found.line).cmp(&(rank(later), &later.path, later.found.line))
        });
        let told = self
            .0
            .chunk_by(|earlier, later| earlier.headline == later.headline)
            .map(|group| -> io::Result<Told> {
                let headed = group.first().map_or(Ok(Told::default()), |leading| {
                    writeln!(err, "{}:", leading.headline).map(|()| Told::line())
                })?;
                let listed = group
                    .iter()
                    .map(|finding| {
                        let Found { line, problem, fix } = &finding.found;
                        writeln!(err, "{}:{line}: {problem}; {fix}", finding.path.display()).map(|()| Told::line())
                    })
                    .collect::<io::Result<Vec<Told>>>()?;
                Ok(Told::total(listed.into_iter().chain([headed])))
            })
            .collect::<io::Result<Vec<Told>>>()?;
        Ok(Told::total(told))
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
