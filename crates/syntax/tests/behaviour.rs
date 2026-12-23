use std::collections::{BTreeMap, BTreeSet};

use claims::{
    Anchor, Claim, Extent, Grain, Heard, Item, Kind, Line, Named, Place, Relation, Said, Start, Step, Utterance,
    Writing,
};
use file_ports::{Joint, Location, Text};
use number_ports::{Count, Ordinal};
use syntax::{Read, Reader, Unheard};
use test_failure::{Failed, Passed};
use toml_derive::Configured;
use toml_ports::Configured;
use workspace::{Holding, Tree, Unfound, Workspace};

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("sources.toml")]
struct Sources {
    library: Location,
    package: BTreeMap<Location, Text>,
    states: Vec<Stating>,
    speaks: Vec<Stating>,
    utters: Vec<Uttering>,
    spans: Vec<Spanning>,
    reads: Vec<Reading>,
}

#[derive(Debug, serde::Deserialize)]
struct Stating {
    source: Text,
    gives: BTreeSet<Stated>,
    #[serde(default)]
    lacks: BTreeSet<Stated>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
struct Stated {
    subject: Pathed,
    relation: Relating,
    kind: Kind,
    object: Pathed,
    line: Line,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
struct Pathed(Text);

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Relating {
    Declares,
    Exports,
    Holds,
    Implements(Anchored),
    Names(Anchored),
    Binds(Anchored),
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Anchored {
    Known,
    Rooted(Ordinal),
    Below(Ordinal),
    Global(Ordinal),
}

#[derive(Debug, serde::Deserialize)]
struct Uttering {
    source: Text,
    said: BTreeSet<Uttered>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
struct Uttered {
    said: Saying,
    line: Line,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Saying {
    Assigned,
    Attributed(Text),
    Commented,
    Compounded,
    Constant,
    Dropped,
    Erased,
    Lettered(Text),
    Looped(Text),
    Nested,
    Unanswered,
}

#[derive(Debug, serde::Deserialize)]
struct Spanning {
    source: Text,
    extents: BTreeSet<Spanned>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
struct Spanned {
    named: Text,
    first: Line,
    last: Line,
}

#[derive(Debug, serde::Deserialize)]
struct Reading {
    files: BTreeMap<Location, Text>,
    heard: BTreeSet<Filed>,
    unreached: BTreeSet<Location>,
    failures: BTreeSet<Misheard>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
struct Filed {
    path: Location,
    module: Pathed,
    place: Place,
    start: Start,
    compiled: Option<Pathed>,
    lines: Count,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Misheard {
    Found(Location),
    Parse(Location),
}

impl Sources {
    fn read(files: BTreeMap<Location, Text>) -> Result<Read, Failed> {
        let at = Location::default();
        let tree = Tree::of(&Holding::from(files), &at, &at)?;
        let Workspace { roots, .. } = Workspace::found(&tree)?;
        Ok(Reader::new(&tree).read(roots))
    }

    fn heard(&self, source: &Text) -> Result<Heard, Failed> {
        let library = (self.library.clone(), source.clone());
        let read = Sources::read(self.package.clone().into_iter().chain([library]).collect())?;
        Ok(read.heard.into_iter().next().ok_or(source)?)
    }
}

impl From<&Item> for Pathed {
    fn from(item: &Item) -> Pathed {
        let krate = Text::from(&Named::from(&item.crated(Grain::Whole)));
        let steps = item.steps().iter().map(|step| match step {
            Step::Spot(at) => Text::told(at),
            Step::Named { .. } | Step::Marked(_) => Text::told(step),
        });
        Pathed(Joint::Path.joining([krate].into_iter().chain(steps)))
    }
}

impl Stating {
    fn told(&self, claims: impl IntoIterator<Item = Claim>) -> Result<Passed, Failed> {
        let told: BTreeSet<Stated> = claims.into_iter().map(Stated::from).collect();
        let missing: BTreeSet<&Stated> = self.gives.difference(&told).collect();
        let wrong: BTreeSet<&Stated> = self.lacks.intersection(&told).collect();
        Passed::equal(&(missing, wrong), &(BTreeSet::new(), BTreeSet::new()))
    }
}

impl From<Claim> for Stated {
    fn from(claim: Claim) -> Stated {
        Stated {
            subject: Pathed::from(&claim.subject),
            relation: Relating::from(claim.relation),
            kind: claim.object.kind(),
            object: Pathed::from(&claim.object),
            line: claim.line,
        }
    }
}

impl From<Relation> for Relating {
    fn from(relation: Relation) -> Relating {
        match relation {
            Relation::Declares => Relating::Declares,
            Relation::Exports => Relating::Exports,
            Relation::Holds => Relating::Holds,
            Relation::Implements(anchor) => Relating::Implements(Anchored::from(anchor)),
            Relation::Names(anchor) => Relating::Names(Anchored::from(anchor)),
            Relation::Binds(anchor) => Relating::Binds(Anchored::from(anchor)),
        }
    }
}

impl From<Anchor> for Anchored {
    fn from(anchor: Anchor) -> Anchored {
        match anchor {
            Anchor::Known => Anchored::Known,
            Anchor::Written { writing: Writing::Rooted, opened } => Anchored::Rooted(opened),
            Anchor::Written { writing: Writing::Below, opened } => Anchored::Below(opened),
            Anchor::Written { writing: Writing::Global, opened } => Anchored::Global(opened),
        }
    }
}

impl From<Utterance> for Uttered {
    fn from(utterance: Utterance) -> Uttered {
        let said = match utterance.said {
            Said::Assigned => Saying::Assigned,
            Said::Attributed(known) => Saying::Attributed(Text::told(&known)),
            Said::Commented => Saying::Commented,
            Said::Compounded => Saying::Compounded,
            Said::Constant => Saying::Constant,
            Said::Dropped => Saying::Dropped,
            Said::Erased => Saying::Erased,
            Said::Lettered(named) => Saying::Lettered(Text::from(&named)),
            Said::Looped(looping) => Saying::Looped(Text::told(&looping)),
            Said::Nested => Saying::Nested,
            Said::Unanswered => Saying::Unanswered,
        };
        Uttered { said, line: utterance.line }
    }
}

impl From<Extent> for Spanned {
    fn from(extent: Extent) -> Spanned {
        Spanned { named: Text::from(&extent.named), first: *extent.lines.start(), last: *extent.lines.end() }
    }
}

impl From<Heard> for Filed {
    fn from(heard: Heard) -> Filed {
        let filing = &heard.filing;
        Filed {
            path: Location::clone(&filing.path),
            module: Pathed::from(&filing.module.own),
            place: filing.place,
            start: filing.start,
            compiled: filing.compiled.as_ref().map(Pathed::from),
            lines: filing.lines,
        }
    }
}

impl From<Unheard> for Misheard {
    fn from(unheard: Unheard) -> Misheard {
        match unheard {
            Unheard::Found(
                Unfound::Read { path, .. } | Unfound::Manifest { path, .. } | Unfound::NoSources { path },
            ) => Misheard::Found(path),
            Unheard::Parse { path, .. } => Misheard::Parse(path),
        }
    }
}

#[test]
fn a_source_states_what_it_declares_exports_holds_and_names() -> Result<Passed, Failed> {
    let sources = Sources::configured()?;
    Passed::all(sources.states.iter().map(|stating| stating.told(sources.heard(&stating.source)?.claims)))
}

#[test]
fn a_body_speaks_for_the_item_around_it() -> Result<Passed, Failed> {
    let sources = Sources::configured()?;
    Passed::all(sources.speaks.iter().map(|stating| stating.told(sources.heard(&stating.source)?.spoken)))
}

#[test]
fn a_source_is_heard_to_say_each_word_a_ban_asks_after_on_its_line() -> Result<Passed, Failed> {
    let sources = Sources::configured()?;
    Passed::all(sources.utters.iter().map(|uttering| {
        let said = sources.heard(&uttering.source)?.said.into_iter().map(Uttered::from);
        Passed::equal(&said.collect(), &uttering.said)
    }))
}

#[test]
fn every_named_item_spans_the_lines_it_is_written_on() -> Result<Passed, Failed> {
    let sources = Sources::configured()?;
    Passed::all(sources.spans.iter().map(|spanning| {
        let extents = sources.heard(&spanning.source)?.extents.into_iter().map(Spanned::from);
        Passed::equal(&extents.collect(), &spanning.extents)
    }))
}

#[test]
fn a_crate_is_read_from_its_roots_through_every_module_they_declare() -> Result<Passed, Failed> {
    Passed::all(Sources::configured()?.reads.into_iter().map(|reading| {
        let Read { failures, heard, unreached } = Sources::read(reading.files)?;
        Passed::all([
            Passed::equal(&heard.into_iter().map(Filed::from).collect(), &reading.heard),
            Passed::equal(&unreached.iter().map(|path| Location::clone(path)).collect(), &reading.unreached),
            Passed::equal(&failures.into_iter().map(Misheard::from).collect(), &reading.failures),
        ])
    }))
}
