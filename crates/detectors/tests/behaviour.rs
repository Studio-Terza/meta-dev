use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use detectors::{Audit, Families, Gold, Half, Scored, Smells, Unsettled};
use file_ports::{Location, Text};
use graph::Program;
use json_derive::Ours;
use json_ports::{Decode, Encode, Json};
use lints::Judge;
use number_ports::Count;
use syntax::{Read, Reader};
use test_failure::{Failed, Passed};
use toml_derive::Configured;
use toml_ports::{Configured, Toml};
use workspace::{Holding, Package, Tree, Workspace};

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("cases.toml")]
struct Cases {
    gold: Text,
    scored: Vec<Halved>,
    checkouts: BTreeMap<Text, BTreeMap<Location, Text>>,
    families: Vec<Paired>,
    smelling: Smelling,
    auditing: Auditing,
}

#[derive(Debug, serde::Deserialize)]
struct Halved {
    half: Half,
    commits: BTreeSet<Text>,
    scores: Vec<Score>,
    tally: Tallied,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
struct Score {
    covered: Count,
    standing: Stood,
}

#[derive(Debug, serde::Deserialize, Ours)]
struct Scoring {
    covered: Count,
    standing: Standing,
}

#[derive(Debug, serde::Deserialize, Ours)]
#[serde(rename_all = "lowercase")]
enum Standing {
    Missed,
    Kept(Vec<Stage>),
    Gone(Vec<Stage>),
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Stood {
    Missed,
    Kept,
    Gone,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize, Ours)]
struct Tallied {
    families: Count,
    found: Count,
    gone: Count,
}

#[derive(Debug, serde::Deserialize)]
struct Paired {
    checkout: Text,
    found: BTreeSet<Family>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, Ours)]
struct Family {
    sites: Vec<Site>,
    shape: Vec<Stage>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, Ours)]
struct Site {
    path: Location,
    start: Count,
    end: Count,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, Ours)]
struct Stage {
    #[serde(default)]
    worn: Vec<Role>,
    shaped: Shaped,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, Ours)]
struct Shaped {
    borne: Vec<Role>,
    taken: Vec<Taken>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, Ours)]
struct Taken {
    marks: Vec<Text>,
    leaves: Vec<Leaf>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, Ours)]
struct Leaf {
    marks: Vec<Text>,
    held: Vec<Role>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, Ours)]
#[serde(rename_all = "lowercase")]
enum Role {
    Threaded(Count),
    Borne(Text),
    Named(Text),
}

#[derive(Debug, serde::Deserialize)]
struct Smelling {
    checkout: Text,
    smells: Text,
    halves: Vec<Smelled>,
}

#[derive(Debug, serde::Deserialize)]
struct Smelled {
    half: Half,
    standings: Vec<Shown>,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
struct Shown {
    owner: Text,
    path: Location,
    standing: Placing,
}

#[derive(Debug, serde::Deserialize, Ours)]
struct Told {
    half: Half,
    smell: Owned,
    shown: Location,
    standing: Placing,
}

#[derive(Debug, serde::Deserialize, Ours)]
struct Owned {
    owner: Text,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize, Ours)]
#[serde(rename_all = "lowercase")]
enum Placing {
    Fixed(Count),
    Gone,
    Unplaced,
    Flagged(Vec<Text>),
}

#[derive(Debug, serde::Deserialize)]
struct Auditing {
    checkout: Text,
    audit: Audit,
    unsettled: Vec<Left>,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Left {
    Unplaced { path: Location, item: Text },
    Unnamed { into: Text },
    Uncovered { into: Text, behaviour: Text },
}

#[derive(Debug)]
struct Checkout {
    tree: Tree,
    packages: Vec<Arc<Package>>,
    program: Program,
}

impl Checkout {
    fn read(files: &BTreeMap<Location, Text>) -> Result<Checkout, Failed> {
        let at = Location::default();
        let tree = Tree::of(&Holding::from(files.clone()), &at, &at)?;
        let Workspace { packages, roots } = Workspace::found(&tree)?;
        let Read { heard, unreached, .. } = Reader::new(&tree).read(roots);
        Ok(Checkout { program: Program::of(heard, unreached), tree, packages })
    }
}

impl Cases {
    fn checkout(&self, named: &Text) -> Result<Checkout, Failed> {
        Checkout::read(self.checkouts.get(named).ok_or(named)?)
    }

    fn families(&self, named: &Text) -> Result<Families, Failed> {
        Ok(Families::of(&self.checkout(named)?.program.graph))
    }

    fn told<Read: Decode>(every: &[impl Encode]) -> Result<Vec<Read>, Failed> {
        every.iter().map(|each| Ok(Json::read(&Json::Compact.written(each)?)?)).collect()
    }
}

impl From<Scoring> for Score {
    fn from(scoring: Scoring) -> Score {
        let standing = match scoring.standing {
            Standing::Missed => Stood::Missed,
            Standing::Kept(_shape) => Stood::Kept,
            Standing::Gone(_shape) => Stood::Gone,
        };
        Score { covered: scoring.covered, standing }
    }
}

impl From<Told> for Shown {
    fn from(told: Told) -> Shown {
        Shown { owner: told.smell.owner, path: told.shown, standing: told.standing }
    }
}

impl From<Unsettled> for Left {
    fn from(unsettled: Unsettled) -> Left {
        match unsettled {
            Unsettled::Unplaced { path, item } => Left::Unplaced { path, item: Text::told(&item) },
            Unsettled::Unnamed { into } => Left::Unnamed { into: Text::told(&into) },
            Unsettled::Uncovered { into, behaviour } => {
                Left::Uncovered { into: Text::told(&into), behaviour: Text::told(&behaviour) }
            }
        }
    }
}

#[test]
fn a_family_is_the_types_whose_methods_take_the_same_steps_and_where_each_step_is_written() -> Result<Passed, Failed> {
    let cases = Cases::configured()?;
    Passed::all(cases.families.iter().map(|paired| {
        let found: Vec<Family> = Cases::told(cases.families(&paired.checkout)?.listed())?;
        Passed::equal(&found.into_iter().collect(), &paired.found)
    }))
}

#[test]
fn a_gold_family_is_missed_kept_or_gone_by_what_is_flagged_before_and_after_it() -> Result<Passed, Failed> {
    let cases = Cases::configured()?;
    let gold = Gold::read(&cases.gold)?;
    Passed::all(cases.scored.iter().map(|halved| {
        let commits = gold.commits(halved.half);
        let read = commits.iter().map(|commit| Ok((*commit, cases.families(commit)?)));
        let flagged = read.collect::<Result<BTreeMap<&Text, Families>, Failed>>()?;
        let scored = gold.scored(halved.half, &flagged);
        let told: Vec<Scoring> = Cases::told(&scored)?;
        Passed::all([
            Passed::equal(&commits, &halved.commits.iter().collect()),
            Passed::equal(&told.into_iter().map(Score::from).collect(), &halved.scores),
            Passed::equal(&Cases::told(&[Scored::tally(&scored)])?.first(), &Some(&halved.tally)),
        ])
    }))
}

#[test]
fn a_smell_stands_flagged_by_the_rules_its_place_breaks_or_says_why_it_cannot_be() -> Result<Passed, Failed> {
    let cases = Cases::configured()?;
    let smelling = &cases.smelling;
    let Checkout { tree, packages, program } = cases.checkout(&smelling.checkout)?;
    let findings = Judge::found(&program, &packages);
    Passed::all(smelling.halves.iter().map(|smelled| {
        let smells: Smells = Toml::read(&smelling.smells)?;
        let told: Vec<Told> = Cases::told(&smells.judged(smelled.half, &tree, &program, &findings))?;
        let halves = Passed::all(told.iter().map(|each| Passed::equal(&each.half, &smelled.half)));
        Passed::all([halves, Passed::equal(&told.into_iter().map(Shown::from).collect(), &smelled.standings)])
    }))
}

#[test]
fn an_audit_is_unsettled_where_it_cites_what_the_program_or_the_audit_does_not_hold() -> Result<Passed, Failed> {
    let cases = Cases::configured()?;
    let Checkout { tree, program, .. } = cases.checkout(&cases.auditing.checkout)?;
    let unsettled = cases.auditing.audit.unsettled(&tree, &program);
    Passed::equal(&unsettled.into_iter().map(Left::from).collect(), &cases.auditing.unsettled)
}
