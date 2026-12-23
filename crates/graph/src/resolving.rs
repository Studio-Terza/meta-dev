use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::sync::Arc;

use number_ports::Ordinal;
use pipeline::{Frontier, Gathered, Measure, Walk, Walked};
use thread_ports::Spread;

use crate::claims::{Anchor, Claim, Grain, Item, Kind, Mark, Node, Relation, Step, Trim, Writing};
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
}

#[derive(Clone, Debug)]
struct Written {
    names: Vec<Named>,
    writing: Writing,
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
struct Landed<'names> {
    names: &'names [Named],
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
    opened: Ordinal,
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
}

#[derive(Debug)]
struct Scopes(BTreeMap<Ordinal, Scope>);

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
            | Kind::Data
            | Kind::Shape
            | Kind::Meta => Space::Either,
        }
    }
}

impl Written {
    fn longer(&self, tail: &[Named]) -> Written {
        Written { names: self.names.iter().chain(tail).cloned().collect(), writing: self.writing }
    }
}

impl Bound<'_> {
    fn keyed(&self) -> Keyed {
        Keyed::Crated(Keying { krate: self.alias.crated(Grain::Whole), names: self.alias.spelled(Grain::Whole) })
    }
}

impl Bindings {
    fn grouped(held: Vec<Vec<Stepped>>) -> Bindings {
        let every =
            held.into_iter().flatten().map(|Stepped { keyed, binding }| BTreeMap::from([(keyed, vec![binding])]));
        Bindings(Arc::new(Measure::total(every)))
    }

    fn of(files: &[Heard], claims: fn(&Heard) -> &Gathered<Claim>) -> Bindings {
        Bindings::grouped(files.spread(|heard| {
            let written = Bindings::written(heard, claims(heard));
            let named = written.filter(|bound| bound.alias.mark() != Some(Mark::UsedWhole));
            named.map(|bound| Stepped { keyed: bound.keyed(), binding: bound.binding }).collect()
        }))
    }

    fn whole(named: &Resolving, files: &[Heard], claims: fn(&Heard) -> &Gathered<Claim>) -> Bindings {
        Bindings::grouped(files.spread(|heard| {
            let written = Bindings::written(heard, claims(heard));
            let whole = written.filter(|bound| bound.alias.mark() == Some(Mark::UsedWhole));
            whole.flat_map(|bound| named.widening(&bound.binding)).collect()
        }))
    }

    fn written<'held>(heard: &Heard, claims: &'held Gathered<Claim>) -> impl Iterator<Item = Bound<'held>> {
        let scopes = Scopes::from(heard);
        let stated = claims.iter().filter(|claim| matches!(claim.relation, Relation::Binds(_)));
        stated.filter_map(move |claim| {
            let binding = scopes.binding(&Asked::of(claim)?)?;
            Some(Bound { alias: &claim.subject, binding })
        })
    }

    fn widened(&self, outer: &Bindings) -> Bindings {
        match (self.0.first_key_value(), outer.0.first_key_value()) {
            (_, None) => self.clone(),
            (None, Some(_outside)) => outer.clone(),
            (Some(_within), Some(_outside)) => {
                let held = outer.0.iter().chain(self.0.iter());
                Bindings(Arc::new(held.map(|(keyed, bindings)| (keyed.clone(), bindings.clone())).collect()))
            }
        }
    }

    fn under(&self, home: &Scope) -> Vec<Written> {
        let above = home.keying(&home.modules);
        let after = self.0.range(Keyed::Crated(above.clone())..).map_while(|(keyed, _bindings)| match keyed {
            Keyed::Crated(keying) => Some(keying),
            Keyed::Crossed(_) | Keyed::Landed(_) => None,
        });
        let within = after.take_while(|keying| {
            keying.krate == above.krate && keying.names.get(..above.names.len()) == Some(above.names.as_slice())
        });
        let direct = within.filter(|keying| matches!(keying.names.get(above.names.len()..), Some([_direct])));
        let rooted = direct.filter_map(|keying| keying.names.split_first());
        rooted.map(|(_root, names)| Written { names: names.to_vec(), writing: Writing::Rooted }).collect()
    }
}

impl Declared {
    fn of(files: &[Heard]) -> Declared {
        let stated = files.spread(|heard| {
            let stating =
                heard.claims.iter().filter(|claim| matches!(claim.relation, Relation::Declares | Relation::Exports));
            stating.collect::<Vec<&Claim>>()
        });
        let objects = || stated.iter().flatten().map(|claim| &claim.object);
        let modules = objects().filter(|item| item.kind() == Kind::Module);
        let lone = |item: &&Item| {
            item.steps().split_last().is_some_and(|(last, above)| {
                let named = matches!(Kind::from(last), Kind::Type | Kind::Trait | Kind::Macro | Kind::Term);
                named && !above.is_empty() && above.iter().all(|step| Kind::from(step) == Kind::Module)
            })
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
        inside.map(|path| Written { names: path.clone(), writing: Writing::Rooted }).collect()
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

    fn opening(names: &[Named]) -> impl Iterator<Item = &[Named]> {
        iter::successors(Some(names), |longer| longer.split_last().map(|(_last, above)| above))
    }

    fn reaching<'names>(
        &self,
        rooted: &Item,
        names: &'names [Named],
        above: &[Named],
        wanted: Space,
    ) -> Option<Landed<'names>> {
        let known = self.0.get(rooted)?;
        let suits = |kind: &&Kind| wanted == Space::Either || (**kind == Kind::Macro) == (wanted == Space::Expanded);
        let mut inside = Paths::opening(names).take_while(|path| path.len() > above.len());
        inside.find_map(|path| known.get(path).filter(suits).map(|kind| Landed { names: path, kind: *kind }))
    }
}

impl<'held> Asked<'held> {
    fn of(claim: &'held Claim) -> Option<Asked<'held>> {
        match claim.relation.anchor()? {
            Anchor::Written { writing, opened } => Some(Asked { opened, object: &claim.object, writing }),
            Anchor::Known => None,
        }
    }
}

impl From<&Heard> for Scopes {
    fn from(heard: &Heard) -> Scopes {
        let rooted = &heard.filing.module.root;
        let opened =
            heard.opened.iter().map(|module| Scope { rooted: rooted.clone(), modules: module.spelled(Grain::Rooted) });
        Scopes(Ordinal::every().zip(opened).collect())
    }
}

impl Scopes {
    fn binding(&self, asked: &Asked<'_>) -> Option<Binding> {
        let scope = self.0.get(&asked.opened)?.clone();
        let written = Written { names: asked.object.spelled(Grain::Whole), writing: asked.writing };
        Some(Binding { scope, written })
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

    pub(crate) fn stated(&self, heard: &Heard, claims: &Gathered<Claim>) -> Vec<Claim> {
        let scopes = Scopes::from(heard);
        let every: BTreeSet<Asked<'_>> = claims.iter().filter_map(Asked::of).collect();
        let answering = every.into_iter().filter_map(|asked| {
            let Binding { scope, written } = scopes.binding(&asked)?;
            let reached = self.reached(&scope, written, Space::from(asked.object.kind()));
            Some((asked, self.item(asked.object, &reached)))
        });
        let answers: BTreeMap<Asked<'_>, Item> = answering.collect();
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
        let homes = Homes(typed.filter_map(|owner| Some((owner, self.home(&Item::from(owner))?))).collect());
        stated.iter().map(|claim| homes.moved(claim)).collect()
    }

    fn home(&self, owner: &Item) -> Option<Item> {
        let rooted = owner.crated(Grain::Rooted);
        let written = owner.spelled(Grain::Rooted);
        let known = self.kind(&rooted, &written, Space::Typed);
        let above = written.split_last().filter(|_named| known.is_none()).map(|(_own, modules)| modules);
        let mut sought = above.into_iter().flat_map(Paths::opening);
        sought.find_map(|modules| {
            let within = Scope { rooted: rooted.clone(), modules: modules.to_vec() };
            let names = written.get(modules.len()..)?.to_vec();
            let reached = self.reached(&within, Written { names, writing: Writing::Below }, Space::Typed);
            let inside = match &reached {
                Reached::Inside { rooted: held, names: found } => self.kind(held, found, Space::Typed),
                Reached::Foreign { .. } => None,
            };
            inside.map(|_declared| self.item(owner, &reached))
        })
    }

    fn widening(&self, glob: &Binding) -> Vec<Stepped> {
        let Binding { scope, written } = glob;
        let brought = match self.reached(scope, written.clone(), Space::Either) {
            Reached::Foreign { .. } => Vec::new(),
            Reached::Inside { rooted, names } => {
                let home = Scope { rooted, modules: names };
                let shown = self.declared.under(&home).into_iter().chain(self.bindings.under(&home));
                shown.map(|inside| Binding { scope: home.clone(), written: inside }).collect()
            }
        };
        let named = brought.into_iter().filter_map(|binding| {
            let name = binding.written.names.last()?;
            let path: Vec<Named> = scope.modules.iter().chain([name]).cloned().collect();
            let own = self.kind(&scope.rooted, &path, Space::Either);
            let stepped = Stepped { keyed: Keyed::Crated(scope.keying(&path)), binding };
            own.map_or(Some(stepped), |_shadowing| None)
        });
        named.collect()
    }

    fn bound(&self, binding: &Binding, wanted: Space) -> Option<Stepped> {
        let Binding { scope, written } = binding;
        let imported = || scope.lookups(written).into_iter().find_map(|lookup| self.picked(lookup, wanted));
        match written.writing {
            Writing::Rooted => self.kind(&scope.rooted, &written.names, wanted).map_or_else(imported, |_declared| None),
            Writing::Below => imported().or_else(|| match self.landed(binding) {
                Some(names) => {
                    let keyed = Keyed::Landed(scope.keying(&names));
                    let landing = Written { names, writing: Writing::Rooted };
                    Some(Stepped { keyed, binding: Binding { scope: scope.clone(), written: landing } })
                }
                None => self.crossed(written),
            }),
            Writing::Global => self.crossed(written),
        }
    }

    fn kind(&self, rooted: &Item, names: &[Named], wanted: Space) -> Option<Kind> {
        let (_last, above) = names.split_last()?;
        self.declared.named.reaching(rooted, names, above, wanted).map(|landed| landed.kind)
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
        let landing = Written { names: names.to_vec(), writing: Writing::Rooted };
        Some(Stepped { keyed, binding: Binding { scope, written: landing } })
    }

    fn landed(&self, binding: &Binding) -> Option<Vec<Named>> {
        let Binding { scope, written } = binding;
        let candidate: Vec<Named> = scope.modules.iter().chain(&written.names).cloned().collect();
        let known = [&self.declared.modules, &self.declared.named];
        let inside = |paths: &Paths| paths.reaching(&scope.rooted, &candidate, &scope.modules, Space::Either).is_some();
        known.into_iter().any(inside).then_some(candidate)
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
                let modules = self.declared.modules.reaching(rooted, names, &[], Space::Either);
                let above = modules.map_or_default(|landed| landed.names);
                let ending = |path: &[Named], at| matches!(path.get(at..), Some([_ended]));
                let wanted = if ending(names, above.len()) { Space::from(object.kind()) } else { Space::Typed };
                let named = self.declared.named.reaching(rooted, names, above, wanted);
                let steps = names.iter().enumerate().map(|(at, name)| {
                    let own = if ending(names, at) { object.kind() } else { Kind::Term };
                    let declared = named.filter(|landed| ending(landed.names, at)).map(|landed| landed.kind);
                    Step::of(if at < above.len() { Kind::Module } else { declared.unwrap_or(own) }, name)
                });
                rooted.stepping(steps)
            }
            Reached::Foreign { krate, names } => self.prelude.item(object.kind(), krate, names),
        }
    }
}

impl From<&Filing> for Scope {
    fn from(filing: &Filing) -> Scope {
        Scope { rooted: filing.module.root.clone(), modules: filing.module.own.spelled(Grain::Rooted) }
    }
}

impl Scope {
    fn keying(&self, names: &[Named]) -> Keying {
        let keyed = self.rooted.spelled(Grain::Whole).into_iter().chain(names.iter().cloned());
        Keying { krate: self.rooted.crated(Grain::Whole), names: keyed.collect() }
    }

    fn lookups<'held>(&self, written: &'held Written) -> Vec<Lookup<'held>> {
        let names = &written.names;
        match (written.writing, names.split_first()) {
            (Writing::Below, Some((first, tail))) => {
                let path: Vec<Named> = self.modules.iter().chain([first]).cloned().collect();
                vec![Lookup { keyed: Keyed::Crated(self.keying(&path)), tail }]
            }
            (Writing::Rooted, Some(_named)) => {
                let openings = Paths::opening(names).take_while(|path| !path.is_empty());
                let splits = openings.filter_map(|path| Some((path, names.get(path.len()..)?)));
                splits.map(|(prefix, tail)| Lookup { keyed: Keyed::Crated(self.keying(prefix)), tail }).collect()
            }
            (Writing::Global, _) | (Writing::Below | Writing::Rooted, None) => Vec::new(),
        }
    }
}
