use std::collections::BTreeSet;
use std::fmt;
use std::io::{self, Write};
use std::sync::Arc;

use file_ports::{Line, Location};

use pipeline::Measure;

use crate::headline::Headline;
use crate::lines::Lines;
use crate::placed::Spans;

#[derive(Debug)]
pub(crate) struct Found {
    line: Line,
    problem: String,
    fix: &'static str,
}

impl Found {
    pub(crate) fn at(line: Line, problem: impl fmt::Display, fix: &'static str) -> Found {
        Found { line, problem: problem.to_string(), fix }
    }
}

#[derive(Debug)]
struct Finding {
    headline: Headline,
    path: Arc<Location>,
    found: Found,
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct Findings(Vec<Finding>);
}

impl Findings {
    pub(crate) fn found(headline: Headline, path: &Arc<Location>, found: impl IntoIterator<Item = Found>) -> Findings {
        Findings(found.into_iter().map(|each| Finding { headline, path: Arc::clone(path), found: each }).collect())
    }

    pub(crate) fn flagging(&self, place: &Location, spans: Option<&Spans>) -> BTreeSet<Headline> {
        let within = |line: Line| spans.is_none_or(|item| item.over(line).is_some());
        let flagging =
            self.0.iter().filter(|finding| finding.path.under(place).is_some() && within(finding.found.line));
        flagging.map(|finding| finding.headline).collect()
    }

    pub(crate) fn written(mut self, err: &mut impl Write) -> io::Result<Lines> {
        self.0.sort_by(|earlier, later| {
            let ahead = (earlier.headline, &earlier.path, earlier.found.line);
            ahead.cmp(&(later.headline, &later.path, later.found.line))
        });
        let told = self
            .0
            .chunk_by(|earlier, later| earlier.headline == later.headline)
            .map(|group| -> io::Result<Lines> {
                let headed = group.first().map_or(Ok(Lines::default()), |leading| {
                    writeln!(err, "{}:", leading.headline).map(|()| Lines::ONE)
                })?;
                let listed = group
                    .iter()
                    .map(|finding| {
                        let Found { line, problem, fix } = &finding.found;
                        writeln!(err, "{}:{line}: {problem}; {fix}", finding.path.display()).map(|()| Lines::ONE)
                    })
                    .collect::<io::Result<Vec<Lines>>>()?;
                Ok(Lines::total(listed.into_iter().chain([headed])))
            })
            .collect::<io::Result<Vec<Lines>>>()?;
        Ok(Lines::total(told))
    }
}
