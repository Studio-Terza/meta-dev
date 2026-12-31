use std::collections::{BTreeMap, BTreeSet};

use file_ports::{Files, Location};
use invariants::Ignoring;
use json_ports::{Json, JsonFailure};
use proc_macro2::LineColumn;

use crate::failure::Failure;
use crate::ignored::Ignored;

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
#[serde(tag = "label", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Printed {
    MetaData {
        project_root: Location,
    },
    Document {
        id: usize,
        uri: Location,
    },
    Range {
        id: usize,
        start: Point,
    },
    Moniker {
        id: usize,
        identifier: Option<String>,
        out_v: Option<usize>,
        in_v: Option<usize>,
    },
    #[serde(rename = "textDocument/references")]
    References {
        out_v: usize,
        in_v: usize,
    },
    Item {
        document: usize,
        out_v: usize,
        in_vs: Vec<usize>,
        property: Option<Property>,
    },
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
enum Property {
    Definitions,
    References,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
struct Point {
    line: usize,
    character: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Spot {
    path: Location,
    point: Point,
}

#[derive(Debug)]
pub(crate) struct Extent {
    from: Spot,
    to: Spot,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Known {
    name: String,
    within: Vec<String>,
    marks: Vec<Mark>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Mark {
    set: usize,
    property: Property,
    spot: Spot,
}

#[derive(Debug)]
pub struct Uses(BTreeMap<Spot, BTreeSet<Spot>>);

impl Spot {
    pub(crate) fn new(path: &Location, at: LineColumn) -> Spot {
        Spot { path: path.clone(), point: Point { line: at.line.saturating_sub(1), character: at.column } }
    }
}

impl Extent {
    pub(crate) fn new(from: Spot, to: Spot) -> Extent {
        Extent { from, to }
    }

    pub(crate) fn holds(&self, spot: &Spot) -> Option<&Extent> {
        (self.from <= *spot && *spot < self.to).then_some(self)
    }
}

impl Known {
    const FILLED: &'static str = "impl";

    fn new(path: &str, marks: Vec<Mark>) -> Option<Known> {
        let lettered = |letter: &char| letter.is_alphanumeric() || *letter == '_';
        let letters: Vec<char> = path.chars().collect();
        let runs = letters.chunk_by(|left, right| lettered(left) == lettered(right));
        let words: Vec<String> = runs.filter(|run| run.iter().all(lettered)).map(String::from_iter).collect();
        let (name, within) = words.split_last()?;
        Some(Known { name: name.clone(), within: within.to_vec(), marks })
    }

    fn filled(&self) -> Option<&Known> {
        self.within.iter().any(|word| word == Known::FILLED).then_some(self)
    }

    fn fills(&self, item: &Known) -> Option<&Known> {
        let home = item.within.last().filter(|_| item.filled().is_none())?;
        self.filled().filter(|own| own.within.contains(home))
    }

    fn printed(printed: &[Printed]) -> BTreeSet<Known> {
        let root = printed.iter().find_map(|each| match each {
            Printed::MetaData { project_root } => Some(project_root),
            _ => None,
        });
        let documents: BTreeMap<usize, Location> = printed
            .iter()
            .filter_map(|each| match each {
                Printed::Document { id, uri } => Some((*id, uri.strip_prefix(root?).ignoring(Ignored::Beyond)?)),
                _ => None,
            })
            .collect();
        let points: BTreeMap<usize, Point> = printed
            .iter()
            .filter_map(|each| match each {
                Printed::Range { id, start } => Some((*id, *start)),
                _ => None,
            })
            .collect();
        let paths: BTreeMap<usize, &String> = printed
            .iter()
            .filter_map(|each| match each {
                Printed::Moniker { id, identifier: Some(path), .. } => Some((*id, path)),
                _ => None,
            })
            .collect();
        let sets: BTreeMap<usize, usize> = printed
            .iter()
            .filter_map(|each| match each {
                Printed::References { out_v, in_v } => Some((*out_v, *in_v)),
                _ => None,
            })
            .collect();
        let mut marks: Vec<Mark> = printed.iter().flat_map(|each| Mark::printed(each, &documents, &points)).collect();
        marks.sort();
        let known = printed.iter().filter_map(|each| match each {
            Printed::Moniker { out_v: Some(named), in_v: Some(path), .. } => {
                let set = *sets.get(named)?;
                let from = marks.partition_point(|mark| mark.set < set);
                let own = marks.iter().skip(from).take_while(|mark| mark.set == set);
                Known::new(paths.get(path)?, own.cloned().collect())
            }
            _ => None,
        });
        known.collect()
    }

    fn spots(&self, sought: Property) -> impl Iterator<Item = Spot> {
        self.marks.iter().filter(move |mark| mark.property == sought).map(|mark| mark.spot.clone())
    }
}

impl Mark {
    fn printed(each: &Printed, documents: &BTreeMap<usize, Location>, points: &BTreeMap<usize, Point>) -> Vec<Mark> {
        match each {
            Printed::Item { document, out_v, in_vs, property: Some(property) } => {
                let starts = in_vs.iter().filter_map(|range| points.get(range));
                let spots =
                    starts.filter_map(|point| Some(Spot { path: documents.get(document)?.clone(), point: *point }));
                spots.map(|spot| Mark { set: *out_v, property: *property, spot }).collect()
            }
            _ => Vec::new(),
        }
    }
}

impl Uses {
    pub fn read(files: &impl Files, path: &Location) -> Result<Uses, Failure> {
        let text = files.read_text(path).map_err(|source| Failure::Unread { path: path.clone(), source })?;
        let printed = Json::every(&text.to_string()).collect::<Result<Vec<Printed>, JsonFailure>>()?;
        let known: Vec<Known> = Known::printed(&printed).into_iter().collect();
        let used = known.chunk_by(|one, two| one.name == two.name).flat_map(|alike| {
            alike.iter().flat_map(move |item| {
                let using = alike.iter().filter_map(|each| each.fills(item)).chain([item]);
                let used: BTreeSet<Spot> = using.flat_map(|each| each.spots(Property::References)).collect();
                item.spots(Property::Definitions).map(move |spot| (spot, used.clone()))
            })
        });
        Ok(Uses(used.collect()))
    }

    pub(crate) fn at(&self, item: &Spot, spot: &Spot) -> Option<&Uses> {
        self.0.get(item).filter(|used| used.contains(spot)).map(|_used| self)
    }

    pub(crate) fn beyond(&self, item: &Spot, apart: &[&Extent]) -> Option<&Uses> {
        let outside = |spot: &&Spot| apart.iter().all(|extent| extent.holds(spot).is_none());
        self.0.get(item)?.iter().find(outside).map(|_used| self)
    }
}
