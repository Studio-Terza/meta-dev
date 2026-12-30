use std::collections::BTreeSet;
use std::fmt;

use crate::{Charter, Graph, Named, Raws, Signature};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bared<'graph> {
    by: &'graph Signature<'graph>,
    breach: Breach<'graph>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Breach<'graph> {
    Out(&'graph BTreeSet<Named<'graph>>),
    Tried(&'graph BTreeSet<Named<'graph>>),
    Outside(&'graph BTreeSet<Named<'graph>>),
    Unmade(&'graph BTreeSet<Named<'graph>>),
}

struct Spelled<'graph>(&'graph BTreeSet<Named<'graph>>);

impl Named<'_> {
    const TEXT: [&'static str; 3] = ["alloc", "string", "String"];
    const NEVER: &'static str = "never";
    const FALLIBLE: [&'static str; 3] = ["core", "result", "Result"];
    const TRIED: [&'static str; 3] = ["core", "convert", "TryFrom"];

    pub(crate) fn raw(&self) -> Option<&Self> {
        let bare = match self {
            Named::Unit => true,
            Named::Path([primitive]) => primitive != Named::NEVER,
            Named::Path(path) => *path == Named::TEXT,
        };
        bare.then_some(self)
    }

    pub(crate) fn fallible(&self) -> Option<&Self> {
        matches!(self, Named::Path(path) if *path == Named::FALLIBLE).then_some(self)
    }

    fn tried(&self) -> Option<&Self> {
        matches!(self, Named::Path(path) if *path == Named::TRIED).then_some(self)
    }
}

impl<'doc> Graph<'doc> {
    #[must_use]
    pub fn bared(&self) -> BTreeSet<Bared<'_>> {
        let judged = self.signatures.iter().filter_map(|by| Some(Bared { by, breach: self.breach(&by.raws)? }));
        judged.collect()
    }

    fn breach<'graph>(&self, raws: &'graph Raws<'doc>) -> Option<Breach<'graph>> {
        let Raws { charter, worn, taken, out, made } = raws;
        let makes = made.iter().any(|name| self.nodes.contains_key(name));
        let tries = worn.as_ref().and_then(Named::tried);
        match (out.first(), taken.first(), tries, charter) {
            (Some(_), ..) => Some(Breach::Out(out)),
            (None, None, ..) => None,
            (None, Some(_), Some(_), _) => Some(Breach::Tried(taken)),
            (None, Some(_), None, Charter::Plain) => Some(Breach::Outside(taken)),
            (None, Some(_), None, Charter::Port) => (!makes).then_some(Breach::Unmade(taken)),
        }
    }
}

impl fmt::Display for Spelled<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.iter().map(ToString::to_string).collect::<Vec<String>>().join(", "))
    }
}

impl fmt::Display for Bared<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Bared { by, breach } = self;
        write!(formatter, "{}: {} ", by.at, by.name)?;
        match breach {
            Breach::Out(raw) => writeln!(formatter, "lets {} out", Spelled(raw)),
            Breach::Tried(raw) => writeln!(formatter, "is a TryFrom of {}, which is a parser's work", Spelled(raw)),
            Breach::Outside(raw) => writeln!(formatter, "names {} outside a port crate", Spelled(raw)),
            Breach::Unmade(raw) => writeln!(formatter, "takes {} and makes no type of ours from it", Spelled(raw)),
        }
    }
}
