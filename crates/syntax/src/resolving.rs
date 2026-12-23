use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pipeline::{Frontier, Measure, Walk, Walked};
use rayon::prelude::*;

use crate::claims::{Anchor, Claim, Filed, Grain, Item, Kin, Kind, Mark, Relation, Trim, Writing, Written};
use crate::named::Named;
use crate::standard::Prelude;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Keying {
    krate: Item,
    names: Vec<Named>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Scoping {
    file: Named,
    name: Named,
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
struct Exports(BTreeMap<Item, BTreeSet<Named>>);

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
    crated: Arc<Crated>,
    scoped: Scoped,
}

#[derive(Debug, Default)]
struct Paths(BTreeMap<Item, BTreeSet<Vec<Named>>>);

#[derive(Debug, Default)]
struct Declared {
    modules: Paths,
    named: Paths,
}

#[derive(Debug)]
pub(crate) struct Resolving {
    bindings: Bindings,
    declared: Arc<Declared>,
    prelude: Arc<Prelude>,
}

#[derive(Debug)]
struct Homes(BTreeMap<Item, Item>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Reached {
    Inside(Vec<Named>),
    Foreign { krate: Named, names: Vec<Named> },
}

#[derive(Clone, Debug)]
struct Scope {
    rooted: Item,
    modules: Vec<Named>,
    file: Named,
}

impl Crated {
    fn bound(&self, scope: &Scope, written: &Written) -> Option<Stepped> {
        let root = scope.rooted.spelled(Grain::Whole).first().cloned()?;
        let keyed: Vec<Named> = [root].into_iter().chain(written.names.iter().cloned()).collect();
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
    fn longer(&self, tail: &[Named]) -> Binding {
        Binding { scope: self.scope.clone(), written: self.written.longer(tail) }
    }
}

impl Bindings {
    fn of(files: &[Filed<'_>]) -> Bindings {
        let held = files.par_iter().flat_map_iter(|filed| {
            let own = Scope::own(filed);
            let written = Bindings::written(filed, &own);
            let keyed = written.filter(|bound| bound.alias.mark() != Some(Mark::UsedWhole)).map(|bound| {
                let named = bound.alias;
                let keying = Keying { krate: named.crated(Grain::Whole), names: named.spelled(Grain::Whole) };
                let scoping = Scoping { file: bound.binding.scope.file.clone(), name: named.naming(Named::clone) };
                (keying, scoping, bound.binding)
            });
            keyed.collect::<Vec<(Keying, Scoping, Binding)>>()
        });
        let bound: Vec<(Keying, Scoping, Binding)> = held.collect();
        let crated = bound.iter().map(|(keying, _scoping, binding)| (keying.clone(), binding.clone())).collect();
        let scoped = bound.iter().map(|(_keying, scoping, binding)| (scoping.clone(), binding.clone())).collect();
        Bindings { crated: Arc::new(Crated(crated)), scoped: Scoped(scoped) }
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

    fn widened(&self, globs: Scoped) -> Bindings {
        let own = self.scoped.0.iter().map(|(scoping, binding)| (scoping.clone(), binding.clone()));
        Bindings { crated: Arc::clone(&self.crated), scoped: Scoped(globs.0.into_iter().chain(own).collect()) }
    }
}

impl Exports {
    fn of(files: &[Filed<'_>]) -> Exports {
        let stated = files.par_iter().flat_map_iter(|filed| filed.claims.stated(Relation::Exports));
        let held: Vec<BTreeMap<Item, BTreeSet<Named>>> = stated
            .map(|claim| {
                let names = BTreeSet::from([claim.object.naming(Named::clone)]);
                BTreeMap::from([(claim.subject.crated(Grain::Whole), names)])
            })
            .collect();
        Exports(Measure::total(held))
    }

    fn named(&self, krate: &Item) -> impl Iterator<Item = &Named> {
        self.0.get(krate).into_iter().flatten()
    }
}

impl Declared {
    fn of(files: &[Filed<'_>]) -> Declared {
        let stated = files.par_iter().flat_map_iter(|filed| filed.claims.stated(Relation::Declares));
        let held: Vec<&Claim> = stated.collect();
        let objects = || held.iter().map(|claim| &claim.object);
        let modules = objects().filter(|item| item.kind() == Kind::Module);
        let typed = objects().filter(|item| matches!(item.kind(), Kind::Type | Kind::Trait));
        let rooted =
            typed.filter(|item| item.steps().first().is_some_and(|step| step.kinded(|kind| kind == Kind::Module)));
        let named = rooted.filter(|item| !item.spelled(Grain::Rooted).is_empty());
        Declared { modules: Paths::of(modules), named: Paths::of(named) }
    }

    fn under(&self, scope: &Scope, module: &[Named]) -> Vec<Written> {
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

    fn held(&self, scope: &Scope) -> impl Iterator<Item = &Vec<Named>> {
        self.0.get(&scope.rooted).into_iter().flatten()
    }

    fn reaching(&self, scope: &Scope, names: &[Named], floor: usize) -> Option<Vec<Named>> {
        let known = self.0.get(&scope.rooted)?;
        let lengths = (floor..=names.len()).rev();
        let mut prefixes = lengths.filter_map(|length| names.get(..length));
        prefixes.find_map(|prefix| known.get(prefix)).cloned()
    }
}

impl Homes {
    fn moved(&self, claim: Claim) -> Claim {
        let housed = |item: &Item| self.0.get(&item.trimmed(Trim::Declared)).map(|home| item.housed(home));
        let [subject, object] = [&claim.subject, &claim.object].map(housed);
        Claim { subject: subject.unwrap_or(claim.subject), object: object.unwrap_or(claim.object), ..claim }
    }
}

impl Resolving {
    pub(crate) fn of(files: &[Filed<'_>]) -> Resolving {
        let (declared, prelude) = (Arc::new(Declared::of(files)), Arc::new(Prelude::read()));
        let named = Resolving { bindings: Bindings::of(files), declared, prelude };
        let globs = named.globbed(files);
        Resolving { bindings: named.bindings.widened(globs), ..named }
    }

    pub(crate) fn within(&self, bodies: &[Filed<'_>]) -> Resolving {
        let bindings = self.bindings.widened(Bindings::of(bodies).scoped);
        Resolving { bindings, declared: Arc::clone(&self.declared), prelude: Arc::clone(&self.prelude) }
    }

    pub(crate) fn stated(&self, filed: &Filed<'_>) -> Vec<Claim> {
        let own = Scope::own(filed);
        let stated: Vec<Claim> = filed.claims.held().map(|claim| self.stating(&own.of(claim), claim)).collect();
        let named = stated.iter().flat_map(|claim| [&claim.subject, &claim.object]);
        let rooted =
            named.filter(|item| item.steps().first().is_some_and(|step| step.kinded(|kind| kind == Kind::Module)));
        let owners: BTreeSet<Item> = rooted.map(|item| item.trimmed(Trim::Declared)).collect();
        let typed = owners.into_iter().filter(|owner| owner.kind() == Kind::Type);
        let homes = Homes(typed.filter_map(|owner| Some((owner.clone(), self.home(&own, &owner)?))).collect());
        stated.into_iter().map(|claim| homes.moved(claim)).collect()
    }

    fn home(&self, own: &Scope, owner: &Item) -> Option<Item> {
        let scope = |modules: &[Named]| Scope {
            rooted: owner.crated(Grain::Rooted),
            modules: modules.to_vec(),
            file: own.file.clone(),
        };
        let written = owner.spelled(Grain::Rooted);
        let known = self.declared.named.reaching(&scope(&[]), &written, written.len());
        let splits = (0..written.len()).rev().filter_map(|at| written.split_at_checked(at));
        let mut sought = known.map_or(Some(splits), |_declared| None).into_iter().flatten();
        sought.find_map(|(modules, names)| {
            let within = scope(modules);
            let reached = self.reached(&within, Written::of(names.to_vec(), Writing::Below));
            let inside = match &reached {
                Reached::Inside(found) => self.declared.named.reaching(&within, found, found.len()),
                Reached::Foreign { .. } => None,
            };
            inside.and_then(|_declared| self.item(&within, owner, &reached))
        })
    }

    fn stating(&self, scope: &Scope, claim: &Claim) -> Claim {
        let anchored = claim.relation.anchor().and_then(Anchor::writing);
        let written = anchored.filter(|_path| claim.subject.kin(&claim.object) == Kin::Own);
        let reached = written.map(|writing| {
            let path = Written::of(claim.object.spelled(Grain::Whole), writing);
            self.reached(scope, path)
        });
        let resolved = reached.and_then(|found| self.item(scope, &claim.object, &found));
        let (object, relation) = resolved.map_or_else(
            || (claim.object.clone(), claim.relation),
            |item| (item, claim.relation.anchoring(Anchor::Known)),
        );
        Claim { subject: claim.subject.clone(), relation, object, line: claim.line }
    }

    fn globbed(&self, files: &[Filed<'_>]) -> Scoped {
        let exports = Exports::of(files);
        let held = files.par_iter().flat_map_iter(|filed| {
            let own = Scope::own(filed);
            let written = Bindings::written(filed, &own);
            let whole = written.filter(|bound| bound.alias.mark() == Some(Mark::UsedWhole));
            let globs = whole.map(|bound| bound.binding);
            globs.flat_map(|glob| self.widening(&exports, &glob)).collect::<Vec<Widened>>()
        });
        Scoped(held.map(|widened| (widened.scoping, widened.binding)).collect())
    }

    fn widening(&self, exports: &Exports, glob: &Binding) -> Vec<Widened> {
        let Binding { scope, written } = glob;
        let reached = self.reached(scope, written.clone());
        let names: Vec<Written> = match &reached {
            Reached::Foreign { krate, names } => {
                let whole = Item::krate(krate.read());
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
        let shadowed = |name: &Named| {
            let path: Vec<Named> = scope.modules.iter().cloned().chain([name.clone()]).collect();
            self.declared.named.reaching(scope, &path, path.len())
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
        let foreign = |spelled: &[Named]| match spelled.split_first() {
            Some((krate, names)) => Reached::Foreign { krate: krate.clone(), names: names.to_vec() },
            None => Reached::Inside(scope.modules.clone()),
        };
        match written.writing {
            Writing::Global => foreign(&written.names),
            Writing::Rooted => Reached::Inside(written.names.clone()),
            Writing::Below => {
                let candidate: Vec<Named> = scope.modules.iter().chain(&written.names).cloned().collect();
                let floor = scope.modules.len() + 1;
                let inside = self
                    .declared
                    .modules
                    .reaching(scope, &candidate, floor)
                    .or_else(|| self.declared.named.reaching(scope, &candidate, floor));
                inside.map_or_else(|| foreign(&written.names), |_known| Reached::Inside(candidate))
            }
        }
    }

    fn item(&self, scope: &Scope, object: &Item, reached: &Reached) -> Option<Item> {
        match reached {
            Reached::Inside(names) => {
                let root = scope.rooted.spelled(Grain::Whole).first().cloned()?;
                let modules = self.declared.modules.reaching(scope, names, 0).unwrap_or_default();
                let within = names.get(modules.len()..)?;
                Some(object.reaching(&root, &modules, within))
            }
            Reached::Foreign { krate, names } => Some(self.prelude.item(object.kind(), krate, names)),
        }
    }
}

impl Scope {
    fn own(filed: &Filed<'_>) -> Scope {
        let stated = filed.claims.stated(Relation::Declares);
        let held = stated.map(|claim| &claim.object).filter(|item| item.kind() == Kind::Module);
        let module = held.min_by_key(|module| module.spelled(Grain::Rooted).len());
        let modules = module.map_or_default(|owned| owned.spelled(Grain::Rooted));
        let rooted = module.map_or_else(|| filed.krate(), |owned| owned.crated(Grain::Rooted));
        Scope { rooted, modules, file: filed.file.clone() }
    }

    fn of(&self, claim: &Claim) -> Scope {
        let held = &claim.subject;
        if held.steps().first().is_some_and(|step| step.kinded(|kind| kind == Kind::Module)) {
            Scope { rooted: held.crated(Grain::Rooted), modules: held.inside(), file: self.file.clone() }
        } else {
            self.clone()
        }
    }
}
