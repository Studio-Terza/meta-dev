use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Location;
use newtype_derive::Newtype;
use pipeline::{Frontier, Measure, Walk, Walked};
use rayon::prelude::*;

use crate::claims::{Anchor, Claim, Claimed, Filed, Grain, Item, Kind, Line, Mark, Read, Relation, Writing, Written};
use crate::spent::{Spent, Stage};

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Id(usize);

impl Id {
    pub(crate) fn at(self) -> usize {
        self.0
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Row {
    pub relation: Relation,
    pub file: Id,
    pub subject: Id,
    pub object: Id,
    pub line: Line,
}

#[derive(Debug)]
pub(crate) struct Filing {
    pub path: Arc<Location>,
    pub read: Read,
    pub krate: String,
    pub compiled: Option<Item>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Keying {
    krate: Item,
    names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Scoping {
    file: String,
    name: String,
}

#[derive(Clone, Debug)]
struct Binding {
    scope: Scope,
    written: Written,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Keyed {
    Crated(Keying),
    Scoped(Scoping),
}

#[derive(Clone, Debug)]
struct Stepped {
    keyed: Keyed,
    binding: Binding,
}

#[derive(Debug)]
struct Following<'held> {
    resolving: &'held Resolving,
    followed: BTreeSet<Keyed>,
    binding: Binding,
}

#[derive(Debug, Default)]
struct Exports(BTreeMap<Item, BTreeSet<String>>);

#[derive(Clone, Debug)]
struct Bound<'held> {
    alias: &'held Item,
    binding: Binding,
}

#[derive(Clone, Debug)]
struct Widened {
    scoping: Scoping,
    binding: Binding,
}

#[derive(Debug, Default)]
struct Crated(BTreeMap<Keying, Binding>);

#[derive(Debug, Default)]
struct Scoped(BTreeMap<Scoping, Binding>);

#[derive(Debug, Default)]
struct Bindings {
    crated: Crated,
    scoped: Scoped,
}

#[derive(Debug, Default)]
struct Paths(BTreeMap<Item, BTreeSet<Vec<String>>>);

#[derive(Debug, Default)]
struct Declared {
    modules: Paths,
    named: Paths,
}

#[derive(Debug)]
struct Resolving {
    bindings: Bindings,
    declared: Declared,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Reached {
    Inside(Vec<String>),
    Foreign { krate: String, names: Vec<String> },
}

#[derive(Clone, Debug)]
struct Scope {
    rooted: Item,
    modules: Vec<String>,
    file: String,
}

#[derive(Debug)]
struct Stating {
    relation: Relation,
    file: Id,
    subject: Item,
    object: Item,
    line: Line,
}

#[derive(Debug)]
pub(crate) struct Resolved {
    names: Vec<Item>,
    filings: Vec<Filing>,
    rows: Vec<Row>,
}

impl Crated {
    fn bound(&self, scope: &Scope, written: &Written) -> Option<Stepped> {
        let root = scope.rooted.spelled(Grain::Whole).first().cloned()?;
        let keyed: Vec<String> = [root].into_iter().chain(written.names.iter().cloned()).collect();
        let lengths = (1..=keyed.len()).rev();
        lengths.filter_map(|length| keyed.get(..length).zip(keyed.get(length..))).find_map(|(prefix, tail)| {
            let keying = Keying { krate: scope.rooted.crated(Grain::Whole), names: prefix.to_vec() };
            self.0.get(&keying).map(|binding| Stepped { keyed: Keyed::Crated(keying), binding: binding.longer(tail) })
        })
    }
}

impl Scoped {
    fn bound(&self, scope: &Scope, written: &Written) -> Option<Stepped> {
        let (first, tail) = written.names.split_first()?;
        let scoping = Scoping { file: scope.file.clone(), name: first.clone() };
        self.0.get(&scoping).map(|binding| Stepped { keyed: Keyed::Scoped(scoping), binding: binding.longer(tail) })
    }
}

impl<'held> Frontier for Following<'held> {
    type Reached = Binding;

    fn stepped(self) -> Walked<Following<'held>, Binding> {
        let Following { resolving, followed, binding } = self;
        let stepped = resolving.bound(&binding).filter(|found| !followed.contains(&found.keyed));
        match stepped {
            Some(Stepped { keyed, binding: onward }) => {
                let onwards = followed.into_iter().chain([keyed]).collect();
                Walked::Going(Following { resolving, followed: onwards, binding: onward })
            }
            None => Walked::Reached(binding),
        }
    }
}

impl Binding {
    fn longer(&self, tail: &[String]) -> Binding {
        Binding { scope: self.scope.clone(), written: self.written.longer(tail) }
    }
}

impl Bindings {
    fn of(files: &[Filed<'_>]) -> Bindings {
        let held = files.par_iter().flat_map_iter(|filed| {
            let own = Scope::own(filed);
            let keyed = Bindings::written(filed, &own).filter_map(|bound| {
                let glob = bound.alias.holds(Mark::UsedWhole);
                let named = glob.map_or(Some(bound.alias), |_whole| None)?;
                let keying = Keying { krate: named.crated(Grain::Whole), names: named.spelled(Grain::Whole) };
                let scoping = Scoping { file: bound.binding.scope.file.clone(), name: named.shown().to_owned() };
                Some((keying, scoping, bound.binding))
            });
            keyed.collect::<Vec<(Keying, Scoping, Binding)>>()
        });
        let bound: Vec<(Keying, Scoping, Binding)> = held.collect();
        let crated = bound.iter().map(|(keying, _scoping, binding)| (keying.clone(), binding.clone())).collect();
        let scoped = bound.iter().map(|(_keying, scoping, binding)| (scoping.clone(), binding.clone())).collect();
        Bindings { crated: Crated(crated), scoped: Scoped(scoped) }
    }

    fn written<'held>(filed: &'held Filed<'_>, own: &'held Scope) -> impl Iterator<Item = Bound<'held>> {
        let stated = filed.claims.stated(Relation::Binds(Anchor::Known));
        stated.filter_map(move |claim| {
            let writing = claim.relation.anchor()?.writing()?;
            let scope = own.of(claim);
            let written = Written::of(claim.object.spelled(Grain::Whole), writing);
            Some(Bound { alias: &claim.subject, binding: Binding { scope, written } })
        })
    }

    fn widened(self, globs: Scoped) -> Bindings {
        let named = globs.0.into_iter().chain(self.scoped.0);
        Bindings { crated: self.crated, scoped: Scoped(named.collect()) }
    }
}

impl Exports {
    fn of(files: &[Filed<'_>]) -> Exports {
        let stated = files.par_iter().flat_map_iter(|filed| filed.claims.stated(Relation::Exports));
        let held: Vec<BTreeMap<Item, BTreeSet<String>>> = stated
            .map(|claim| {
                let names = BTreeSet::from([claim.object.shown().to_owned()]);
                BTreeMap::from([(claim.subject.crated(Grain::Whole), names)])
            })
            .collect();
        Exports(Measure::total(held))
    }

    fn named(&self, krate: &Item) -> impl Iterator<Item = &String> {
        self.0.get(krate).into_iter().flatten()
    }
}

impl Declared {
    fn of(files: &[Filed<'_>]) -> Declared {
        let stated = files.par_iter().flat_map_iter(|filed| filed.claims.stated(Relation::Declares));
        let held: Vec<&Claim> = stated.collect();
        let modules = held.iter().filter_map(|claim| {
            let module = claim.object.kinded(Kind::Module)?;
            module.spelled(Grain::Whole).first()?;
            Some(module)
        });
        let named = held.iter().flat_map(|claim| [&claim.subject, &claim.object]).filter_map(|item| {
            let named = item.kinded(Kind::Type).or_else(|| item.kinded(Kind::Trait))?;
            named.under().filter(|rooted| !rooted.spelled(Grain::Rooted).is_empty())
        });
        Declared { modules: Paths::of(modules), named: Paths::of(named) }
    }

    fn modules(&self, scope: &Scope, names: &[String], floor: usize) -> Option<Vec<String>> {
        self.modules.reaching(scope, names, floor)
    }

    fn named(&self, scope: &Scope, names: &[String], floor: usize) -> Option<Vec<String>> {
        self.named.reaching(scope, names, floor)
    }

    fn under(&self, scope: &Scope, module: &[String]) -> Vec<Written> {
        let known = self.named.held(scope);
        let inside = known.filter(|path| path.split_last().is_some_and(|(_name, under)| under == module));
        inside.map(|path| Written::of(path.clone(), Writing::Rooted)).collect()
    }
}

impl Paths {
    fn of<'held>(held: impl Iterator<Item = &'held Item>) -> Paths {
        let known = held
            .map(|item| BTreeMap::from([(item.crated(Grain::Rooted), BTreeSet::from([item.spelled(Grain::Rooted)]))]));
        Paths(Measure::total(known))
    }

    fn held(&self, scope: &Scope) -> impl Iterator<Item = &Vec<String>> {
        self.0.get(&scope.rooted).into_iter().flatten()
    }

    fn reaching(&self, scope: &Scope, names: &[String], floor: usize) -> Option<Vec<String>> {
        let known = self.0.get(&scope.rooted)?;
        let lengths = (floor..=names.len()).rev();
        let mut prefixes = lengths.filter_map(|length| names.get(..length));
        prefixes.find(|prefix| known.contains(*prefix)).map(<[String]>::to_vec)
    }
}

impl Resolving {
    fn of(files: &[Filed<'_>]) -> Resolving {
        let named = Resolving { bindings: Bindings::of(files), declared: Declared::of(files) };
        let globs = named.globbed(files);
        Resolving { bindings: named.bindings.widened(globs), declared: named.declared }
    }

    fn globbed(&self, files: &[Filed<'_>]) -> Scoped {
        let exports = Exports::of(files);
        let held = files.par_iter().flat_map_iter(|filed| {
            let own = Scope::own(filed);
            let written = Bindings::written(filed, &own);
            let globs = written.filter_map(|bound| bound.alias.holds(Mark::UsedWhole).map(|_whole| bound.binding));
            globs.flat_map(|glob| self.widening(&exports, &glob)).collect::<Vec<Widened>>()
        });
        Scoped(held.map(|widened| (widened.scoping, widened.binding)).collect())
    }

    fn widening(&self, exports: &Exports, glob: &Binding) -> Vec<Widened> {
        let Binding { scope, written } = glob;
        let reached = self.reached(scope, written.clone());
        let names: Vec<Written> = match &reached {
            Reached::Foreign { krate, names } => {
                let whole = Item::of(Kind::Crate, krate, &[]);
                let shown = exports.named(&whole);
                shown
                    .map(|name| {
                        let path = [krate.clone()].into_iter().chain(names.clone()).chain([name.clone()]);
                        Written::of(path.collect(), Writing::Global)
                    })
                    .collect()
            }
            Reached::Inside(names) => self.declared.under(scope, names),
        };
        let shadowed = |name: &String| {
            let path: Vec<String> = scope.modules.iter().cloned().chain([name.clone()]).collect();
            self.declared.named(scope, &path, path.len())
        };
        let shown = names.into_iter().filter_map(|reaches| {
            let name = reaches.names.last()?.clone();
            shadowed(&name).map_or(Some((name, reaches)), |_own| None)
        });
        shown
            .map(|(name, reaches)| {
                let scoping = Scoping { file: scope.file.clone(), name };
                Widened { scoping, binding: Binding { scope: scope.clone(), written: reaches } }
            })
            .collect()
    }

    fn bound(&self, binding: &Binding) -> Option<Stepped> {
        let Binding { scope, written } = binding;
        match written.writing {
            Writing::Rooted => self.bindings.crated.bound(scope, written),
            Writing::Below => self.bindings.scoped.bound(scope, written),
            Writing::Global => None,
        }
    }

    fn reached(&self, scope: &Scope, written: Written) -> Reached {
        let binding = Binding { scope: scope.clone(), written };
        let start = Following { resolving: self, followed: BTreeSet::new(), binding };
        self.classified(&Walk::walked(start))
    }

    fn classified(&self, bound: &Binding) -> Reached {
        let Binding { scope, written } = bound;
        let foreign = |spelled: &[String]| match spelled.split_first() {
            Some((krate, names)) => Reached::Foreign { krate: krate.clone(), names: names.to_vec() },
            None => Reached::Inside(scope.modules.clone()),
        };
        match written.writing {
            Writing::Global => foreign(&written.names),
            Writing::Rooted => Reached::Inside(written.names.clone()),
            Writing::Below => {
                let candidate: Vec<String> = scope.modules.iter().chain(&written.names).cloned().collect();
                let floor = scope.modules.len() + 1;
                let inside = self
                    .declared
                    .modules(scope, &candidate, floor)
                    .or_else(|| self.declared.named(scope, &candidate, floor));
                inside.map_or_else(|| foreign(&written.names), |_known| Reached::Inside(candidate))
            }
        }
    }

    fn item(&self, scope: &Scope, object: &Item, reached: &Reached) -> Option<Item> {
        match reached {
            Reached::Inside(names) => {
                let root = scope.rooted.spelled(Grain::Whole).first().cloned()?;
                let modules = self.declared.modules(scope, names, 0).unwrap_or_default();
                let within = names.get(modules.len()..)?;
                Some(object.reaching(&root, &modules, within))
            }
            Reached::Foreign { krate, names } => Some(Item::of(object.kind(), krate, names)),
        }
    }
}

impl Stating {
    fn of(resolving: &Resolving, own: &Scope, file: Id, claim: &Claim) -> Stating {
        let scope = own.of(claim);
        let anchored = claim.relation.anchor().and_then(Anchor::writing);
        let written = anchored.filter(|_path| claim.subject.sibling(&claim.object).is_some());
        let reached = written.map(|writing| {
            let path = Written::of(claim.object.spelled(Grain::Whole), writing);
            resolving.reached(&scope, path)
        });
        let resolved = reached.and_then(|found| resolving.item(&scope, &claim.object, &found));
        let (object, relation) = resolved.map_or_else(
            || (claim.object.clone(), claim.relation),
            |item| (item, claim.relation.anchoring(Anchor::Known)),
        );
        Stating { relation, file, subject: claim.subject.clone(), object, line: claim.line }
    }

    fn both(&self) -> [&Item; 2] {
        [&self.subject, &self.object]
    }
}

impl Scope {
    fn own(filed: &Filed<'_>) -> Scope {
        let stated = filed.claims.stated(Relation::Declares);
        let held = stated.filter_map(|claim| claim.object.kinded(Kind::Module));
        let module = held.min_by_key(|module| module.spelled(Grain::Rooted).len());
        let modules = module.map_or_default(|owned| owned.spelled(Grain::Rooted));
        let crate_item = Item::of(Kind::Crate, filed.krate(), &[]);
        let rooted = module.map_or(crate_item, |owned| owned.crated(Grain::Rooted));
        Scope { rooted, modules, file: filed.file.read().to_owned() }
    }

    fn of(&self, claim: &Claim) -> Scope {
        let subject = &claim.subject;
        let naming = subject.kinded(Kind::Module).map(|module| module.spelled(Grain::Rooted));
        let binding = match claim.relation {
            Relation::Binds(_anchor) => {
                let alias = subject.spelled(Grain::Rooted);
                alias.split_last().map(|(_name, under)| under.to_vec())
            }
            Relation::Names(_anchor) | Relation::Fills(_anchor) => None,
            Relation::Declares
            | Relation::Exports
            | Relation::Mentions
            | Relation::Calls
            | Relation::Implements
            | Relation::Builds
            | Relation::Returns
            | Relation::Holds
            | Relation::Situates => None,
        };
        let modules = binding.or(naming).unwrap_or_else(|| self.modules.clone());
        let stated = subject.crated(Grain::Rooted);
        let under = Some(stated).filter(|held| *held != subject.crated(Grain::Whole));
        let rooted = under.unwrap_or_else(|| self.rooted.clone());
        Scope { rooted, modules, file: self.file.clone() }
    }
}

impl Resolved {
    pub(crate) fn of(claimed: &Claimed, spent: &mut Spent) -> Resolved {
        let files: Vec<Filed<'_>> = claimed.files().collect();
        let resolving = spent.timed(Stage::Read, || Resolving::of(&files));
        let filings: Vec<Filing> = claimed
            .files()
            .map(|filed| Filing {
                path: filed.shown(),
                read: filed.situation(),
                krate: filed.krate().to_owned(),
                compiled: filed.compiled().cloned(),
            })
            .collect();
        let stated: Vec<Stating> = spent.timed(Stage::Resolve, || {
            files
                .par_iter()
                .enumerate()
                .flat_map_iter(|(at, filed)| {
                    let own = Scope::own(filed);
                    let held = filed.claims.held();
                    held.map(|claim| Stating::of(&resolving, &own, Id::new(at), claim)).collect::<Vec<Stating>>()
                })
                .collect()
        });
        spent.timed(Stage::Intern, || {
            let mut held: Vec<&Item> = stated.par_iter().flat_map_iter(Stating::both).collect();
            held.par_sort_unstable();
            held.dedup();
            let mut rows: Vec<Row> = stated
                .par_iter()
                .map(|stating| {
                    let [subject, object] = stating.both().map(|item| Resolved::id(&held, item));
                    Row { relation: stating.relation, file: stating.file, subject, object, line: stating.line }
                })
                .collect();
            let names: Vec<Item> = held.into_iter().cloned().collect();
            rows.par_sort_unstable();
            rows.dedup();
            Resolved { names, filings, rows }
        })
    }

    fn id(names: &[&Item], item: &Item) -> Id {
        match names.binary_search(&item) {
            Ok(at) => Id::new(at),
            Err(_unknown) => unreachable!("every item a row names was interned from that row"),
        }
    }

    pub(crate) fn stated(&self, relation: Relation) -> impl Iterator<Item = &Row> {
        let wanted = relation.keyed();
        let first = self.rows.partition_point(|row| row.relation.keyed() < wanted);
        let past = self.rows.partition_point(|row| row.relation.keyed() <= wanted);
        self.rows.get(first..past).into_iter().flatten()
    }

    pub(crate) fn item(&self, id: Id) -> &Item {
        let known = self.names.get(id.at());
        known.unwrap_or_else(|| unreachable!("every id names an item the graph read"))
    }

    pub(crate) fn read(&self) -> impl Iterator<Item = &Arc<Location>> {
        self.filings.iter().map(|filing| &filing.path)
    }

    pub(crate) fn filing(&self, file: Id) -> &Filing {
        let known = self.filings.get(file.at());
        known.unwrap_or_else(|| unreachable!("every row names a file the graph read"))
    }
}
