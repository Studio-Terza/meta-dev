use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pipeline::{Frontier, Gathered, Measure, Walk, Walked};
use rayon::prelude::*;

use crate::claims::{Anchor, Claim, Grain, Item, Kin, Kind, Mark, Node, Relation, Step, Trim, Writing, Written};
use crate::heard::{Filing, Heard};
use crate::named::Named;
use crate::standard::Prelude;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Keying {
    krate: Item,
    names: Vec<Named>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Keyed {
    Crated(Keying),
    Crossed(Keying),
    Landed(Keying),
    Scoped { file: Named, name: Named },
}

#[derive(Clone, Debug)]
struct Binding {
    scope: Scope,
    written: Written,
}

#[derive(Clone, Debug)]
struct Stepped {
    keyed: Keyed,
    binding: Binding,
}

#[derive(Debug)]
struct Lookup<'held> {
    keyed: Keyed,
    tail: &'held [Named],
}

#[derive(Debug)]
struct Following<'held> {
    resolving: &'held Resolving,
    followed: BTreeSet<Keyed>,
    wanted: Space,
    binding: Binding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Space {
    Expanded,
    Typed,
    Either,
}

#[derive(Clone, Debug)]
struct Bound<'held> {
    alias: &'held Item,
    binding: Binding,
}

#[derive(Clone, Debug)]
struct Bindings(Arc<BTreeMap<Keyed, Vec<Binding>>>);

#[derive(Clone, Copy, Debug)]
struct Landed {
    depth: usize,
    kind: Kind,
}

#[derive(Debug, Default)]
struct Paths(BTreeMap<Item, BTreeMap<Vec<Named>, Kind>>);

#[derive(Debug, Default)]
struct Declared {
    modules: Paths,
    named: Paths,
    libraries: BTreeMap<Named, Scope>,
}

#[derive(Debug)]
pub(crate) struct Resolving {
    bindings: Bindings,
    declared: Arc<Declared>,
    prelude: Arc<Prelude>,
}

#[derive(Debug)]
struct Homes<'held>(BTreeMap<Node<'held>, Item>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Asked<'held> {
    above: Node<'held>,
    object: &'held Item,
    writing: Writing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Reached {
    Inside { rooted: Item, names: Vec<Named> },
    Foreign { krate: Named, names: Vec<Named> },
}

#[derive(Clone, Debug)]
struct Scope {
    rooted: Item,
    modules: Vec<Named>,
    file: Named,
}

impl<'held> Frontier for Following<'held> {
    type Reached = Binding;

    fn stepped(self) -> Walked<Following<'held>, Binding> {
        let Following { resolving, followed, wanted, binding } = self;
        let stepped = resolving.bound(&binding, wanted).filter(|found| !followed.contains(&found.keyed));
        match stepped {
            Some(Stepped { keyed, binding: onward }) => {
                let onwards = followed.into_iter().chain([keyed]).collect();
                Walked::Going(Following { resolving, followed: onwards, wanted, binding: onward })
            }
            None => Walked::Reached(binding),
        }
    }
}

impl From<Kind> for Space {
    fn from(kind: Kind) -> Space {
        match kind {
            Kind::Macro => Space::Expanded,
            Kind::Type | Kind::Trait => Space::Typed,
            Kind::Crate
            | Kind::Module
            | Kind::Term
            | Kind::Local
            | Kind::Program
            | Kind::Protocol
            | Kind::Query
            | Kind::Shape
            | Kind::Meta => Space::Either,
        }
    }
}

impl Bound<'_> {
    fn keyed(&self) -> [Keyed; 2] {
        let keying = Keying { krate: self.alias.crated(Grain::Whole), names: self.alias.spelled(Grain::Whole) };
        let scoped = Keyed::Scoped { file: self.binding.scope.file.clone(), name: Named::from(self.alias) };
        [Keyed::Crated(keying), scoped]
    }
}

impl Bindings {
    fn grouped(held: Vec<Stepped>) -> Bindings {
        let every = held.into_iter().map(|Stepped { keyed, binding }| BTreeMap::from([(keyed, vec![binding])]));
        Bindings(Arc::new(Measure::total(every)))
    }

    fn of(files: &[Heard], claims: fn(&Heard) -> &Gathered<Claim>) -> Bindings {
        let held = files.par_iter().flat_map_iter(|heard| {
            let written = Bindings::written(&heard.filing, claims(heard));
            let named = written.filter(|bound| bound.alias.mark() != Some(Mark::UsedWhole));
            let stepping =
                named.flat_map(|bound| bound.keyed().map(|keyed| Stepped { keyed, binding: bound.binding.clone() }));
            stepping.collect::<Vec<Stepped>>()
        });
        Bindings::grouped(held.collect())
    }

    fn whole(named: &Resolving, files: &[Heard], claims: fn(&Heard) -> &Gathered<Claim>) -> Bindings {
        let held = files.par_iter().flat_map_iter(|heard| {
            let written = Bindings::written(&heard.filing, claims(heard));
            let whole = written.filter(|bound| bound.alias.mark() == Some(Mark::UsedWhole));
            whole.flat_map(|bound| named.widening(&bound.binding)).collect::<Vec<Stepped>>()
        });
        Bindings::grouped(held.collect())
    }

    fn written<'held>(filing: &Filing, claims: &'held Gathered<Claim>) -> impl Iterator<Item = Bound<'held>> {
        let own = Scope::from(filing);
        let stated = claims.iter().filter(|claim| matches!(claim.relation, Relation::Binds(_)));
        stated.filter_map(move |claim| {
            let writing = claim.relation.anchor()?.writing()?;
            let scope = own.of(&claim.subject);
            let written = Written::of(claim.object.spelled(Grain::Whole), writing);
            Some(Bound { alias: &claim.subject, binding: Binding { scope, written } })
        })
    }

    fn widened(&self, outer: &Bindings) -> Bindings {
        match (self.0.is_empty(), outer.0.is_empty()) {
            (_, true) => self.clone(),
            (true, false) => outer.clone(),
            (false, false) => {
                let held = outer.0.iter().chain(self.0.iter());
                Bindings(Arc::new(held.map(|(keyed, bindings)| (keyed.clone(), bindings.clone())).collect()))
            }
        }
    }

    fn under(&self, home: &Scope) -> Vec<Written> {
        let above = home.keying(&home.modules);
        let after = self.0.range(Keyed::Crated(above.clone())..).map_while(|(keyed, _bindings)| match keyed {
            Keyed::Crated(keying) => Some(keying),
            Keyed::Crossed(_) | Keyed::Landed(_) | Keyed::Scoped { .. } => None,
        });
        let within = after.take_while(|keying| {
            keying.krate == above.krate && keying.names.get(..above.names.len()) == Some(above.names.as_slice())
        });
        let direct = within.filter(|keying| keying.names.len() == above.names.len() + 1);
        direct.map(|keying| Written::of(keying.names.iter().skip(1).cloned().collect(), Writing::Rooted)).collect()
    }
}

impl Declared {
    fn of(files: &[Heard]) -> Declared {
        let stated = files.par_iter().flat_map_iter(|heard| {
            heard.claims.iter().filter(|claim| matches!(claim.relation, Relation::Declares | Relation::Exports))
        });
        let held: Vec<&Claim> = stated.collect();
        let objects = || held.iter().map(|claim| &claim.object);
        let modules = objects().filter(|item| item.kind() == Kind::Module);
        let lone = |item: &&Item| match item.steps().split_last() {
            Some((last, above)) => {
                let named = matches!(Kind::from(last), Kind::Type | Kind::Trait | Kind::Macro | Kind::Term);
                named && !above.is_empty() && above.iter().all(|step| Kind::from(step) == Kind::Module)
            }
            None => false,
        };
        let filings = files.iter().map(|heard| &heard.filing);
        let libraries = filings.filter(|filing| filing.compiled.is_some() && filing.module.own == filing.module.root);
        Declared {
            modules: Paths::of(modules),
            named: Paths::of(objects().filter(lone)),
            libraries: libraries.map(|filing| (Named::from(&filing.krate), Scope::from(&**filing))).collect(),
        }
    }

    fn under(&self, home: &Scope) -> Vec<Written> {
        let known = self.named.0.get(&home.rooted).into_iter().flatten().map(|(path, _kind)| path);
        let inside = known.filter(|path| path.split_last().is_some_and(|(_name, under)| under == home.modules));
        inside.map(|path| Written::of(path.clone(), Writing::Rooted)).collect()
    }
}

impl Paths {
    fn of<'held>(held: impl Iterator<Item = &'held Item>) -> Paths {
        let mut every: Vec<(Item, Vec<Named>, Kind)> =
            held.map(|item| (item.crated(Grain::Rooted), item.spelled(Grain::Rooted), item.kind())).collect();
        every.sort_by_key(|(_rooted, _names, kind)| Reverse(*kind));
        let known = every.into_iter().map(|(rooted, names, kind)| BTreeMap::from([(rooted, vec![(names, kind)])]));
        let grouped: BTreeMap<Item, Vec<(Vec<Named>, Kind)>> = Measure::total(known);
        Paths(grouped.into_iter().map(|(rooted, paths)| (rooted, paths.into_iter().collect())).collect())
    }

    fn reaching(&self, rooted: &Item, names: &[Named], floor: usize, wanted: Space) -> Option<Landed> {
        let known = self.0.get(rooted)?;
        let suits = |kind: &&Kind| match wanted {
            Space::Expanded => **kind == Kind::Macro,
            Space::Typed => **kind != Kind::Macro,
            Space::Either => true,
        };
        let mut lengths = (floor..=names.len()).rev();
        let landing = |depth: usize| known.get(names.get(..depth)?).filter(suits);
        lengths.find_map(|depth| landing(depth).map(|kind| Landed { depth, kind: *kind }))
    }
}

impl<'held> Asked<'held> {
    fn of(claim: &'held Claim) -> Option<Asked<'held>> {
        let writing = claim.relation.anchor()?.writing()?;
        Some(Asked { above: claim.subject.node(Trim::Housed), object: &claim.object, writing })
    }
}

impl Homes<'_> {
    fn moved(&self, claim: &Claim) -> Claim {
        let housed = |item: &Item| self.0.get(&item.node(Trim::Declared)).map(|home| item.housed(home));
        let [subject, object] =
            [&claim.subject, &claim.object].map(|item| housed(item).unwrap_or_else(|| item.clone()));
        Claim { subject, object, ..*claim }
    }
}

impl Resolving {
    pub(crate) fn of(files: &[Heard]) -> Resolving {
        let (declared, prelude) = (Arc::new(Declared::of(files)), Arc::new(Prelude::read()));
        let named = Resolving { bindings: Bindings::of(files, |heard| &heard.claims), declared, prelude };
        let globs = Bindings::whole(&named, files, |heard| &heard.claims);
        Resolving { bindings: named.bindings.widened(&globs), ..named }
    }

    pub(crate) fn within(&self, files: &[Heard]) -> Resolving {
        let bindings = self.bindings.widened(&Bindings::of(files, |heard| &heard.spoken));
        let named = Resolving { bindings, declared: Arc::clone(&self.declared), prelude: Arc::clone(&self.prelude) };
        let globs = Bindings::whole(&named, files, |heard| &heard.spoken);
        Resolving { bindings: named.bindings.widened(&globs), ..named }
    }

    pub(crate) fn stated(&self, filing: &Filing, claims: &Gathered<Claim>) -> Vec<Claim> {
        let own = Scope::from(filing);
        let every: BTreeSet<Asked<'_>> = claims.iter().filter_map(Asked::of).collect();
        let answers: BTreeMap<Asked<'_>, Item> =
            every.into_iter().map(|asked| (asked, self.answered(&own, asked))).collect();
        let stating = claims.iter().map(|claim| {
            let answered = Asked::of(claim).and_then(|asked| answers.get(&asked));
            answered.map_or_else(
                || claim.clone(),
                |found| {
                    let relation = claim.relation.anchoring(Anchor::Known);
                    Claim { subject: claim.subject.clone(), relation, object: found.clone(), line: claim.line }
                },
            )
        });
        let stated: Vec<Claim> = stating.collect();
        let named = stated.iter().flat_map(|claim| [&claim.subject, &claim.object]);
        let rooted = named.filter(|item| item.steps().first().is_some_and(|step| Kind::from(step) == Kind::Module));
        let owners: BTreeSet<Node<'_>> = rooted.map(|item| item.node(Trim::Declared)).collect();
        let typed = owners.into_iter().filter(|owner| owner.kind() == Kind::Type);
        let homes = Homes(typed.filter_map(|owner| Some((owner, self.home(&own, &Item::from(owner))?))).collect());
        stated.iter().map(|claim| homes.moved(claim)).collect()
    }

    fn home(&self, own: &Scope, owner: &Item) -> Option<Item> {
        let rooted = owner.crated(Grain::Rooted);
        let written = owner.spelled(Grain::Rooted);
        let known = self.kind(&rooted, &written, Space::Typed);
        let splits = (0..written.len()).rev().filter_map(|at| written.split_at_checked(at));
        let mut sought = known.map_or(Some(splits), |_declared| None).into_iter().flatten();
        sought.find_map(|(modules, names)| {
            let within = Scope { rooted: rooted.clone(), modules: modules.to_vec(), file: own.file.clone() };
            let reached = self.reached(&within, Written::of(names.to_vec(), Writing::Below), Space::Typed);
            let inside = match &reached {
                Reached::Inside { rooted: held, names: found } => self.kind(held, found, Space::Typed),
                Reached::Foreign { .. } => None,
            };
            inside.map(|_declared| self.item(owner, &reached))
        })
    }

    fn answered(&self, own: &Scope, asked: Asked<'_>) -> Item {
        let Asked { above, object, writing } = asked;
        let written = Written::of(object.spelled(Grain::Whole), writing);
        let reached = self.reached(&own.of(&Item::from(above)), written, Space::from(object.kind()));
        self.item(object, &reached)
    }

    fn widening(&self, glob: &Binding) -> Vec<Stepped> {
        let Binding { scope, written } = glob;
        let brought = match self.reached(scope, written.clone(), Space::Either) {
            Reached::Foreign { .. } => Vec::new(),
            Reached::Inside { rooted, names } => {
                let home = Scope { rooted, modules: names, file: scope.file.clone() };
                let shown = self.declared.under(&home).into_iter().chain(self.bindings.under(&home));
                shown.map(|inside| Binding { scope: home.clone(), written: inside }).collect()
            }
        };
        let named = brought.into_iter().filter_map(|binding| {
            let name = binding.written.names.last()?.clone();
            let path: Vec<Named> = scope.modules.iter().chain([&name]).cloned().collect();
            let own = self.kind(&scope.rooted, &path, Space::Either);
            let keyed = [Keyed::Crated(scope.keying(&path)), Keyed::Scoped { file: scope.file.clone(), name }];
            let stepping = keyed.map(|each| Stepped { keyed: each, binding: binding.clone() });
            own.map_or(Some(stepping), |_shadowing| None)
        });
        named.flatten().collect()
    }

    fn bound(&self, binding: &Binding, wanted: Space) -> Option<Stepped> {
        let Binding { scope, written } = binding;
        let imported = || scope.lookups(written).into_iter().find_map(|lookup| self.picked(lookup, wanted));
        match written.writing {
            Writing::Rooted => self.kind(&scope.rooted, &written.names, wanted).map_or_else(imported, |_declared| None),
            Writing::Below => imported().or_else(|| match self.landed(binding) {
                Some(path) => {
                    let keyed = Keyed::Landed(scope.keying(&path));
                    let landing = Binding { scope: scope.clone(), written: Written::of(path, Writing::Rooted) };
                    Some(Stepped { keyed, binding: landing })
                }
                None => self.crossed(written),
            }),
            Writing::Global => self.crossed(written),
        }
    }

    fn kind(&self, rooted: &Item, names: &[Named], wanted: Space) -> Option<Kind> {
        self.declared.named.reaching(rooted, names, names.len(), wanted).map(|landed| landed.kind)
    }

    fn picked(&self, lookup: Lookup<'_>, wanted: Space) -> Option<Stepped> {
        let Lookup { keyed, tail } = lookup;
        let bindings = self.bindings.0.get(&keyed)?;
        let expanding = |binding: &&Binding| {
            let crossed = self.crossed(&binding.written).map(|stepped| stepped.binding);
            let home = crossed.as_ref().unwrap_or(binding);
            self.kind(&home.scope.rooted, &home.written.names, Space::Expanded).is_some()
        };
        let typed = || bindings.iter().rev().find(|binding| !expanding(binding));
        let picked = match (wanted, tail) {
            (_, [_, ..]) | (Space::Typed, []) => typed(),
            (Space::Expanded, []) => bindings.iter().find(expanding).or(bindings.last()),
            (Space::Either, []) => typed().or(bindings.last()),
        }?;
        let binding = Binding { scope: picked.scope.clone(), written: picked.written.longer(tail) };
        Some(Stepped { keyed, binding })
    }

    fn crossed(&self, written: &Written) -> Option<Stepped> {
        let (krate, names) = written.names.split_first()?;
        let scope = self.declared.libraries.get(krate)?.clone();
        let keyed = Keyed::Crossed(scope.keying(names));
        Some(Stepped { keyed, binding: Binding { scope, written: Written::of(names.to_vec(), Writing::Rooted) } })
    }

    fn landed(&self, binding: &Binding) -> Option<Vec<Named>> {
        let Binding { scope, written } = binding;
        let candidate: Vec<Named> = scope.modules.iter().chain(&written.names).cloned().collect();
        let floor = scope.modules.len() + 1;
        let known = [&self.declared.modules, &self.declared.named].into_iter();
        let mut inside = known.filter_map(|paths| paths.reaching(&scope.rooted, &candidate, floor, Space::Either));
        inside.next().map(|_known| candidate)
    }

    fn reached(&self, scope: &Scope, written: Written, wanted: Space) -> Reached {
        let binding = Binding { scope: scope.clone(), written };
        let Binding { scope: home, written: found } =
            Walk::walked(Following { resolving: self, followed: BTreeSet::new(), wanted, binding });
        match (found.writing, found.names.split_first()) {
            (Writing::Rooted, _) => Reached::Inside { rooted: home.rooted, names: found.names },
            (Writing::Below | Writing::Global, Some((krate, names))) => {
                Reached::Foreign { krate: krate.clone(), names: names.to_vec() }
            }
            (Writing::Below | Writing::Global, None) => Reached::Inside { rooted: home.rooted, names: home.modules },
        }
    }

    fn item(&self, object: &Item, reached: &Reached) -> Item {
        match reached {
            Reached::Inside { rooted, names } => {
                let modules = self.declared.modules.reaching(rooted, names, 0, Space::Either);
                let above = modules.map_or(0, |landed| landed.depth);
                let whole = names.len() == above + 1;
                let wanted = if whole { Space::from(object.kind()) } else { Space::Typed };
                let named = self.declared.named.reaching(rooted, names, above + 1, wanted);
                let steps = (1..).zip(names).map(|(at, name)| {
                    let own = if at == names.len() { object.kind() } else { Kind::Term };
                    let declared = named.filter(|landed| landed.depth == at).map(|landed| landed.kind);
                    Step::of(if at <= above { Kind::Module } else { declared.unwrap_or(own) }, name)
                });
                rooted.stepping(steps)
            }
            Reached::Foreign { krate, names } => self.prelude.item(object.kind(), krate, names),
        }
    }
}

impl From<&Filing> for Scope {
    fn from(filing: &Filing) -> Scope {
        Scope {
            rooted: filing.module.root.clone(),
            modules: filing.module.own.spelled(Grain::Rooted),
            file: filing.file.clone(),
        }
    }
}

impl Scope {
    fn of(&self, held: &Item) -> Scope {
        if held.kin(&self.rooted) == Kin::Own && held.steps().first() == self.rooted.steps().first() {
            Scope { rooted: held.crated(Grain::Rooted), modules: held.inside(), file: self.file.clone() }
        } else {
            self.clone()
        }
    }

    fn keying(&self, names: &[Named]) -> Keying {
        let keyed = self.rooted.spelled(Grain::Whole).into_iter().chain(names.iter().cloned());
        Keying { krate: self.rooted.crated(Grain::Whole), names: keyed.collect() }
    }

    fn lookups<'held>(&self, written: &'held Written) -> Vec<Lookup<'held>> {
        let names = &written.names;
        match (written.writing, names.split_first()) {
            (Writing::Below, Some((first, tail))) => {
                vec![Lookup { keyed: Keyed::Scoped { file: self.file.clone(), name: first.clone() }, tail }]
            }
            (Writing::Rooted, Some(_named)) => {
                let splits = (1..=names.len()).rev().filter_map(|at| names.split_at_checked(at));
                splits.map(|(prefix, tail)| Lookup { keyed: Keyed::Crated(self.keying(prefix)), tail }).collect()
            }
            (Writing::Global, _) | (Writing::Below | Writing::Rooted, None) => Vec::new(),
        }
    }
}
