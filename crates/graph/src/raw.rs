use std::collections::BTreeSet;
use std::fmt;

use petgraph::graphmap::DiGraphMap;
use petgraph::visit::{Dfs, Walker};
use rustdoc_types::ItemKind;

use crate::{Borne, Charter, Graph, Named, Place, Raws, Spelled};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bared<'graph> {
    name: &'graph str,
    at: &'graph Place,
    breach: Breach<'graph>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Breach<'graph> {
    Out(&'graph BTreeSet<Named<'graph>>),
    Tried(&'graph BTreeSet<Named<'graph>>),
    Outside(&'graph BTreeSet<Named<'graph>>),
    Unmade(&'graph BTreeSet<Named<'graph>>),
    Forged(&'graph Named<'graph>),
    Led(&'graph Named<'graph>),
    Caught(&'graph Named<'graph>),
}

impl Named<'_> {
    const TEXT: [&'static str; 3] = ["alloc", "string", "String"];
    const NEVER: &'static str = "never";
    const FALLIBLE: [&'static str; 3] = ["core", "result", "Result"];
    const TRIED: [&'static str; 3] = ["core", "convert", "TryFrom"];
    const ERROR: [&'static str; 3] = ["core", "error", "Error"];
    const LOCATION: [&'static str; 3] = ["file_ports", "location", "Location"];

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
        let signed = self.signatures.iter().filter_map(|by| {
            let breach = self.breach(&by.raws)?;
            Some(Bared { name: by.name, at: &by.at, breach })
        });
        signed.chain(self.forged()).chain(self.led()).chain(self.caught()).collect()
    }

    fn led(&self) -> impl Iterator<Item = Bared<'_>> {
        let outside = self.signatures.iter().filter(|by| by.raws.charter != Charter::Port);
        outside.filter_map(|by| {
            let path = by.output.iter().find(|name| matches!(name, Named::Path(path) if *path == Named::LOCATION))?;
            Some(Bared { name: by.name, at: &by.at, breach: Breach::Led(path) })
        })
    }

    fn caught(&self) -> impl Iterator<Item = Bared<'_>> {
        let erring = self.has.iter().filter(|[_, worn]| matches!(worn, Named::Path(path) if *path == Named::ERROR));
        let errors: BTreeSet<Named<'doc>> = erring.map(|[own, _]| *own).collect();
        self.signatures.iter().filter_map(move |by| {
            let error = by.taken.iter().find(|name| errors.contains(name))?;
            let chosen = by.given.iter().filter(|name| by.raws.worn.is_none() || by.owners.contains(name));
            let caught = by.given.is_empty() || chosen.into_iter().any(|name| !errors.contains(name));
            caught.then_some(Bared { name: by.name, at: &by.at, breach: Breach::Caught(error) })
        })
    }

    fn forged(&self) -> impl Iterator<Item = Bared<'_>> {
        let reading = self.signatures.iter().filter(|by| !by.raws.taken.is_empty()).flat_map(|by| &by.raws.made);
        let asked = reading.filter(|name| self.nodes.get(name) == Some(&ItemKind::Trait)).copied();
        let leant = self.borne.iter().flat_map(|each| each.leans.iter().map(|lean| (each.worn, *lean)));
        let leaning: DiGraphMap<Named<'doc>, ()> = leant.collect();
        let trusted: BTreeSet<Named<'doc>> =
            asked.flat_map(|worn| Dfs::new(&leaning, worn).iter(&leaning).collect::<Vec<_>>()).collect();
        let forged = self.borne.iter().filter(move |each| each.leans.is_empty() && trusted.contains(&each.worn));
        forged.filter_map(|Borne { worn, bearer, at, .. }| match worn {
            Named::Path([.., name]) => Some(Bared { name, at, breach: Breach::Forged(bearer) }),
            Named::Path([]) | Named::Unit => None,
        })
    }

    fn breach<'graph>(&self, raws: &'graph Raws<'doc>) -> Option<Breach<'graph>> {
        let Raws { charter, worn, taken, out, made } = raws;
        let makes = made.iter().any(|name| self.nodes.contains_key(name));
        let tries = worn.as_ref().and_then(Named::tried);
        match (out.first(), taken.first(), tries, charter) {
            (Some(_), ..) => Some(Breach::Out(out)),
            (None, None, ..) => None,
            (None, Some(_), Some(_), _) => Some(Breach::Tried(taken)),
            (None, Some(_), None, Charter::Plain | Charter::Feature) => Some(Breach::Outside(taken)),
            (None, Some(_), None, Charter::Port) => (!makes).then_some(Breach::Unmade(taken)),
        }
    }
}

impl fmt::Display for Spelled<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.iter().map(ToString::to_string).collect::<Vec<String>>().join(", "))
    }
}

impl fmt::Display for Place {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl fmt::Display for Bared<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Bared { name, at, breach } = self;
        write!(formatter, "{at}: {name} ")?;
        match breach {
            Breach::Out(raw) => writeln!(formatter, "lets {} out", Spelled(raw)),
            Breach::Tried(raw) => writeln!(formatter, "is a TryFrom of {}, which is a parser's work", Spelled(raw)),
            Breach::Outside(raw) => writeln!(formatter, "names {} outside a port crate", Spelled(raw)),
            Breach::Unmade(raw) => writeln!(formatter, "takes {} and makes no type of ours from it", Spelled(raw)),
            Breach::Forged(raw) => {
                writeln!(formatter, "vouches that a parser makes a type of ours, and {raw} wears it")
            }
            Breach::Led(path) => writeln!(formatter, "gives back a {path} outside a port crate"),
            Breach::Caught(error) => {
                writeln!(formatter, "takes the error {error}, and what it gives back is not an error")
            }
        }
    }
}
