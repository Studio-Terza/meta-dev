use std::collections::{BTreeMap, BTreeSet};

use cargo_ports::{Bearing, Mutants, Placed};
use console_ports::{Answer, Argument, Exit};
use file_ports::{Joint, Location, Part, Text};
use github_ports::{Annotation, Level, Message, StepOutput};
use json_derive::Ours;
use json_ports::Json;
use newtype_derive::{Newtype, Serialize};
use number_ports::Count;
use pipeline::{Measure, Stepping, Walk};

use crate::cone::{Crate, Metadata, Reached};
use crate::failure::Failure;
use crate::kills::Mutant;
use crate::named::{Argued, Assigned, File, Unsplit};
use crate::transform::{Filing, Outputs, Transform};

#[derive(Clone, Debug)]
pub struct Plan {
    workspace: File,
    per_shard: Count,
    diff: File,
    changed: File,
    base: File,
    head: File,
    unselected: File,
    shards: File,
    output: File,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct Listed {
    name: Mutant,
    file: File,
    package: Crate,
    genre: Genre,
}

#[derive(Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, serde::Serialize)]
pub(crate) enum Genre {
    FnValue,
    BinaryOperator,
    UnaryOperator,
    StructField,
    MatchArm,
    MatchArmGuard,
}

#[derive(Ours, Debug, serde::Serialize)]
pub(crate) struct Census {
    mutants: Count,
    crates: BTreeMap<Crate, Count>,
    kinds: BTreeMap<Genre, Count>,
}

#[derive(newtype_derive::Measure, Debug, Default)]
struct Partition {
    selected: Vec<Listed>,
    unselected: Vec<Listed>,
}

#[derive(Ours, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct Scope {
    slice: Count,
    slices: Count,
    package: Crate,
}

#[derive(Ours, Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Shard {
    scopes: Vec<Scope>,
}

#[derive(Ours, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Shards(Vec<Shard>);

#[derive(Clone, Debug, Default)]
struct Filling {
    scopes: Vec<Scope>,
    tally: Count,
}

#[derive(Debug)]
struct Packing(Vec<Filling>);

#[derive(Debug)]
struct Piece {
    scope: Scope,
    tally: Count,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Picked {
    tested: Vec<Root>,
    depended: Vec<Crate>,
}

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Root(Location);

#[derive(Debug)]
struct Changed<'cone> {
    tested: BTreeSet<Root>,
    depended: BTreeMap<Crate, Root>,
    cone: &'cone Reached,
}

#[derive(derive_more::Display, Debug)]
#[display("mutants: the base metadata is unread, so every one reruns: {_0}")]
struct Unread<'cone>(&'cone Text);

#[derive(derive_more::Display, Debug)]
#[display(
    "mutants: {selected} of {whole} selected, {in_diff} in the diff, the rest carried forward as killed; in {shards} shards"
)]
struct Planned {
    selected: Count,
    whole: Count,
    in_diff: Count,
    shards: Count,
}

impl Argued for Plan {
    fn argued(given: &[Argument]) -> Option<Plan> {
        let [workspace, count, diff, changed, base, head, unselected, shards, output] = given else { return None };
        count.named().map(|per_shard| Plan {
            workspace: File::from(workspace),
            per_shard,
            diff: File::from(diff),
            changed: File::from(changed),
            base: File::from(base),
            head: File::from(head),
            unselected: File::from(unselected),
            shards: File::from(shards),
            output: File::from(output),
        })
    }
}

impl Transform for Plan {
    fn inputs(&self) -> Vec<File> {
        [&self.workspace, &self.diff, &self.changed, &self.base, &self.head].map(File::clone).to_vec()
    }

    fn judged(&self, texts: &[Text]) -> Result<Outputs, Failure> {
        let [listed, diff, numstat, base, head] = texts else { return Err(Failure::Usage) };
        let workspace = Listed::all(listed)?;
        let census = Census::of(&workspace);
        let whole = Count::of(&workspace);
        let in_diff: BTreeSet<Mutant> = Listed::all(diff)?.into_iter().map(|mutant| mutant.name).collect();
        let metadata = Metadata::read(head)?;
        let cone = metadata.reached(base, numstat)?;
        let changed = Changed::read(numstat, &metadata, &cone)?;
        let Partition { selected, unselected } =
            Partition::total(workspace.into_iter().map(|mutant| changed.parted(mutant, &in_diff)));
        let shards = Shards::planned(&selected, Count::shared(Count::of(&selected), self.per_shard));
        let planned = Planned {
            selected: Count::of(&selected),
            whole,
            in_diff: Count::of(&in_diff),
            shards: Count::of(&shards.0),
        };
        let told =
            [changed.said()?, Message::told(&planned), census.said()?].map(|said| Annotation::new(Level::Notice, said));
        let answer = Answer::from(Exit::Clean).showing(Joint::Run.joining(told));
        let names = Joint::Lines.joining(unselected.iter().map(|mutant| &mutant.name));
        Ok(Outputs::new(answer)
            .filing(Filing::Written, self.unselected.clone(), names)
            .filing(Filing::Written, self.shards.clone(), shards.written()?)
            .filing(Filing::Appended, self.output.clone(), Text::told(&shards.output()?)))
    }
}

impl Listed {
    pub(crate) fn all(text: &Text) -> Result<Vec<Listed>, Failure> {
        Ok(Json::every(text).next().unwrap_or_else(|| Ok(Vec::new()))?)
    }
}

impl Census {
    pub(crate) fn of(listed: &[Listed]) -> Census {
        Census {
            mutants: Count::of(listed),
            crates: Count::grouped(listed.iter().map(|mutant| mutant.package.clone())),
            kinds: Count::grouped(listed.iter().map(|mutant| mutant.genre)),
        }
    }

    pub(crate) fn said(&self) -> Result<Message, Failure> {
        Json::Compact.written(self).map(|said| Message::told(&said)).map_err(Failure::Unserialized)
    }
}

impl<'cone> Changed<'cone> {
    fn read(numstat: &Text, metadata: &Metadata, cone: &'cone Reached) -> Result<Changed<'cone>, Failure> {
        let paths = Unsplit::paths(numstat)?;
        let inside = metadata.inside();
        let depended: BTreeMap<Crate, Root> = match cone {
            Reached::Every { .. } => BTreeMap::new(),
            Reached::Crates { depended, .. } => {
                depended.keys().filter_map(|name| Some((name.clone(), Root(inside.get(name)?.clone())))).collect()
            }
        };
        let tests = Part::Named(Location::from(Placed::Tests));
        let inside_tests = paths.iter().filter(|path| path.components().any(|part| part == tests));
        let above = |path: &Location| path.components().take_while(|part| *part != tests).collect();
        let tested = inside_tests.map(|path| Root(above(path)));
        Ok(Changed { tested: tested.collect(), depended, cone })
    }

    fn parted(&self, mutant: Listed, in_diff: &BTreeSet<Mutant>) -> Partition {
        let blind = matches!(self.cone, Reached::Every { .. });
        let reached = self.tested.iter().chain(self.depended.values()).any(|root| mutant.file.inside(&root.0).is_ok());
        if blind || in_diff.contains(&mutant.name) || reached {
            Partition { selected: vec![mutant], unselected: Vec::new() }
        } else {
            Partition { selected: Vec::new(), unselected: vec![mutant] }
        }
    }

    fn said(&self) -> Result<Message, Failure> {
        match self.cone {
            Reached::Every { unread, .. } => Ok(Message::told(&Unread(unread))),
            Reached::Crates { .. } => {
                let tested = self.tested.iter().cloned().collect();
                let picked = Picked { tested, depended: self.depended.keys().cloned().collect() };
                Json::Compact.written(&picked).map(|said| Message::told(&said)).map_err(Failure::Unserialized)
            }
        }
    }
}

impl Shards {
    pub(crate) fn planned(selected: &[Listed], count: Count) -> Shards {
        let capacity = Count::shared(Count::of(selected), count);
        let held = Count::grouped(selected.iter().map(|mutant| mutant.package.clone()));
        let mut largest: Vec<Piece> =
            held.into_iter().flat_map(|(package, tally)| Piece::cut(&package, tally, capacity)).collect();
        largest.sort_by(|one, two| two.tally.cmp(&one.tally).then(one.scope.cmp(&two.scope)));
        let Packing(filled) = Walk::stepped(Packing(count.each().map(|_shard| Filling::default()).collect()), largest);
        let kept = filled.into_iter().filter(|filling| !filling.scopes.is_empty());
        Shards(kept.map(|Filling { scopes, .. }| Shard { scopes }).collect())
    }

    pub(crate) fn tally(&self) -> Count {
        Count::of(&self.0)
    }

    pub(crate) fn read(text: &Text) -> Result<Shards, Failure> {
        Json::read(text).map_err(Failure::Shards)
    }

    pub(crate) fn written(&self) -> Result<Text, Failure> {
        Json::Compact.written(self).map(|listed| Joint::Lines.joining([listed])).map_err(Failure::Unserialized)
    }

    pub(crate) fn scopes(&self, shard: Count) -> Option<Vec<Scope>> {
        shard.held(&self.0).map(|held| held.scopes.clone())
    }

    pub(crate) fn output(&self) -> Result<StepOutput, Failure> {
        let indices: Vec<Count> = self.tally().each().collect();
        let listed = Json::Compact.written(&indices).map_err(Failure::Unserialized)?;
        StepOutput::told(&Assigned::Shards, &listed).map_err(Failure::Unassigned)
    }
}

impl Stepping for Packing {
    type Item = Piece;

    fn stepped(self, piece: Piece) -> Packing {
        let Packing(filled) = self;
        let least = filled.iter().enumerate().min_by_key(|(_at, held)| held.tally);
        let emptiest = least.map(|(at, _held)| at);
        let placed = filled
            .into_iter()
            .enumerate()
            .map(|(at, held)| if Some(at) == emptiest { held.joined(&piece) } else { held });
        Packing(placed.collect())
    }
}

impl Filling {
    fn joined(self, piece: &Piece) -> Filling {
        let Filling { scopes, tally } = self;
        let held = scopes.into_iter().chain([piece.scope.clone()]).collect();
        Filling { scopes: held, tally: tally.joined(piece.tally) }
    }
}

impl Scope {
    pub(crate) fn mutants(self, bearing: Bearing, output: &File) -> Mutants {
        let Scope { slice, slices, package } = self;
        Mutants { bearing, output: Text::told(output), package: Text::told(&package), slice, slices }
    }
}

impl Piece {
    fn cut(package: &Crate, tally: Count, capacity: Count) -> Vec<Piece> {
        let slices = Count::shared(tally, capacity);
        let scoped = slices.each().map(|slice| Scope { slice, slices, package: package.clone() });
        scoped.map(|scope| Piece { scope, tally: Count::shared(tally, slices) }).collect()
    }
}
