use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use claims::{Anchor, Claim, Filing, Grain, Item, Kind, Line, Mark, Named, Relation, Step};
use file_ports::{Joint, Location, Text};
use graph::{Author, Id, Member, Program, Queries, Resolved, Shaped, Slot, Typed};
use syntax::{Read, Reader};
use test_failure::{Exit, Failed, Passed};
use toml_derive::Configured;
use toml_ports::Configured;
use workspace::{Holding, Tree, Workspace};

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("programs.toml")]
struct Programs {
    packages: BTreeMap<Location, Text>,
    resolves: Vec<Resolving>,
    afforded: Afforded,
    placed: Placed,
}

#[derive(Debug, serde::Deserialize)]
struct Resolving {
    files: BTreeMap<Location, Text>,
    gives: BTreeSet<Edge>,
    #[serde(default)]
    speaks: BTreeSet<Edge>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
struct Edge {
    path: Location,
    subject: Pathed,
    relation: Relation,
    kind: Kind,
    object: Pathed,
    line: Line,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
struct Pathed(Text);

#[derive(Debug, serde::Deserialize)]
struct Afforded {
    files: BTreeMap<Location, Text>,
    queries: BTreeSet<Text>,
    read: Vec<Location>,
    unreached: Vec<Location>,
    ours: Vec<Pathed>,
    theirs: Vec<Pathed>,
    fields: BTreeSet<Fielded>,
    method: Vec<Method>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
struct Fielded {
    owner: Pathed,
    named: Vec<Pathed>,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
struct Method {
    owner: Pathed,
    named: Pathed,
    receiver: Option<Mark>,
    author: Author,
    worn: Option<Pathed>,
    colour: Option<Vec<Pathed>>,
    line: Line,
    spanned: RangeInclusive<Line>,
    given: Vec<Worded>,
    known: Vec<Text>,
    shape: Shaped<Pathed>,
    carried: Vec<Pathed>,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
struct Worded(Vec<Pathed>, Vec<Worded>);

#[derive(Debug, serde::Deserialize)]
struct Placed {
    files: BTreeMap<Location, Text>,
    path: Location,
    elsewhere: Location,
    named: Named,
    spans: Vec<RangeInclusive<Line>>,
    unnamed: Named,
}

impl Programs {
    fn program(&self, files: &BTreeMap<Location, Text>) -> Result<Program, Failed> {
        let at = Location::default();
        let held = self.packages.iter().chain(files).map(|(path, text)| (path.clone(), text.clone()));
        let tree = Tree::of(&Holding::from(held.collect::<BTreeMap<Location, Text>>()), &at, &at)?;
        let Workspace { roots, .. } = Workspace::found(&tree)?;
        let Read { heard, unreached, .. } = Reader::new(&tree).read(roots);
        Ok(Program::of(heard, unreached))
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

impl Pathed {
    fn every(graph: &Resolved, ids: impl IntoIterator<Item = Id>) -> Vec<Pathed> {
        ids.into_iter().map(|id| Pathed::from(graph.item(id))).collect()
    }
}

impl Edge {
    fn of(filing: &Filing, claim: &Claim) -> Edge {
        let [subject, object] = [&claim.subject, &claim.object].map(Pathed::from);
        let (path, kind) = (Location::clone(&filing.path), claim.object.kind());
        Edge { path, subject, relation: claim.relation, kind, object, line: claim.line }
    }

    fn stated(graph: &Resolved) -> BTreeSet<Edge> {
        let known = [Relation::Names, Relation::Binds, Relation::Implements].map(|relation| relation(Anchor::Known));
        let relations = [Relation::Declares, Relation::Exports, Relation::Holds].into_iter().chain(known);
        let edges = relations.flat_map(|relation| graph.stated(relation)).map(|row| {
            let [subject, object] = [row.subject, row.object].map(|id| graph.item(id).clone());
            Edge::of(graph.filing(row.file), &Claim::new(subject, row.relation, object, row.line))
        });
        edges.collect()
    }

    fn spoken(program: &Program) -> BTreeSet<Edge> {
        let bodies = program.bodies.iter();
        bodies.flat_map(|speech| speech.claims.iter().map(|claim| Edge::of(&speech.filing, claim))).collect()
    }
}

impl Method {
    fn read(graph: &Resolved, owner: Id, member: &Member) -> Method {
        let method = member.method;
        let given = graph.given(method);
        let types = given.into_iter().flat_map(Slot::types);
        Method {
            owner: Pathed::from(graph.item(owner)),
            named: Pathed::from(graph.item(method)),
            receiver: graph.receiver(method),
            author: graph.author(method),
            worn: graph.worn(method).map(Pathed::from),
            colour: graph.colour(method).map(|colour| Pathed::every(graph, colour)),
            line: member.line,
            spanned: graph.spanned(member),
            given: given.into_iter().flat_map(|slot| &slot.written).map(|typed| Worded::of(graph, typed)).collect(),
            known: types.filter_map(|typed| typed.known(graph)).map(|known| Text::told(&known)).collect(),
            shape: graph.shaped(method).mapped(&|id| Pathed::from(graph.item(*id))),
            carried: Pathed::every(graph, graph.shaped(method).held().copied()),
        }
    }
}

impl Worded {
    fn of(graph: &Resolved, typed: &Typed) -> Worded {
        let within = typed.within.iter().map(|inner| Worded::of(graph, inner));
        Worded(Pathed::every(graph, typed.leaf.held.iter().copied()), within.collect())
    }
}

#[test]
fn a_name_written_in_a_file_is_an_edge_to_the_item_it_stands_for() -> Result<Exit, Failed> {
    let programs = Programs::configured()?;
    Passed::all(programs.resolves.iter().map(|case| {
        let program = programs.program(&case.files)?;
        let (stated, spoken) = (Edge::stated(&program.graph), Edge::spoken(&program));
        let missing = case.gives.difference(&stated).chain(case.speaks.difference(&spoken));
        Passed::equal(&missing.collect(), &Vec::<&Edge>::new())
    }))
}

#[test]
fn every_method_is_an_affordance_with_its_receiver_its_author_and_the_types_it_takes_and_gives() -> Result<Exit, Failed>
{
    let programs = Programs::configured()?;
    let graph = programs.program(&programs.afforded.files)?.graph;
    let owned = graph.owners().flat_map(|owned| owned.members.iter().map(move |member| (owned.owner, member)));
    let methods = owned.map(|(owner, member)| Method::read(&graph, owner, member)).collect::<Vec<Method>>();
    let expected = &programs.afforded.method;
    let checked = expected.iter().map(|method| {
        let found = methods.iter().find(|read| read.named == method.named);
        Passed::equal(&found, &Some(method))
    });
    Passed::all(checked.chain([Passed::equal(&methods.len(), &expected.len())]))
}

#[test]
fn a_type_has_its_fields_and_is_ours_or_theirs() -> Result<Exit, Failed> {
    let programs = Programs::configured()?;
    let Afforded { files, queries, read, unreached, ours, theirs, fields, .. } = &programs.afforded;
    let program = programs.program(files)?;
    let graph = &program.graph;
    let declared = graph.stated(Relation::Declares).filter(|row| graph.item(row.object).kind() == Kind::Type);
    let held = declared.flat_map(|row| {
        let owner = Pathed::from(graph.item(row.object));
        let slots = graph.fields(row.object);
        slots.map(move |slot| Fielded { owner: owner.clone(), named: Pathed::every(graph, slot.named()) })
    });
    let heads = graph.slots().iter().map(|slot| Passed::equal(&slot.head(), &slot.named().next()));
    let authored = |every: &[Pathed], author: Author| {
        let ids = graph.slots().iter().flat_map(Slot::named);
        let matching: BTreeSet<Id> = ids.filter(|id| every.contains(&Pathed::from(graph.item(*id)))).collect();
        let found = Passed::equal(&matching.len(), &every.len());
        Passed::all(matching.iter().map(|id| Passed::equal(&graph.author(*id), &author)).chain([found]))
    };
    let Queries(asked) = graph.queries();
    Passed::all([
        Passed::equal(&held.collect(), fields),
        Passed::all(heads),
        authored(ours, Author::Ours),
        authored(theirs, Author::Theirs),
        Passed::equal(&asked, queries),
        Passed::equal(&program.unreached.iter().map(|path| Location::clone(path)).collect(), unreached),
        Passed::equal(&graph.read().map(|filing| Location::clone(&filing.path)).collect(), read),
    ])
}

#[test]
fn a_name_is_placed_where_the_items_that_bear_it_are_written() -> Result<Exit, Failed> {
    let programs = Programs::configured()?;
    let Placed { files, path, elsewhere, named, spans, unnamed } = &programs.placed;
    let program = programs.program(files)?;
    Passed::all([
        Passed::equal(&program.placed(path, named), spans),
        Passed::equal(&program.placed(path, unnamed), &Vec::new()),
        Passed::equal(&program.placed(elsewhere, named), &Vec::new()),
    ])
}
