use std::collections::{BTreeMap, BTreeSet};

use file_ports::Location;
use newtype::{Newtype, Wrapping};
use ra_ap_hir::{Crate, Module, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_load_cargo::{LoadCargoConfig, ProcMacroServerChoice, load_workspace_at};
use ra_ap_project_model::{CargoConfig, RustLibSource};
use ra_ap_vfs::Vfs;

#[derive(Debug, thiserror::Error)]
#[error("cannot load the workspace for the graph: {0}")]
pub struct Unloaded(String);

impl Unloaded {
    fn at(root: &Location, failed: &impl std::fmt::Display) -> Unloaded {
        Unloaded(format!("{}: {failed}", root.display()))
    }
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Named(String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Node {
    krate: Named,
    name: Named,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Wiring {
    Written,
    Derived,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Edged {
    ty: Node,
    implements: Node,
    wiring: Wiring,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rooted {
    edges: BTreeSet<Edged>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Graphed {
    rooted: BTreeMap<Named, Rooted>,
}

#[derive(Debug)]
pub struct Analysed {
    db: RootDatabase,
    vfs: Vfs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Everything,
    Only(Vec<Location>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaching {
    Library,
    Workspace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wanted {
    Read,
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Filed {
    file: Named,
    rooted: Rooted,
}

impl Reaching {
    fn sysroot(self) -> Option<RustLibSource> {
        match self {
            Reaching::Library => Some(RustLibSource::Discover),
            Reaching::Workspace => None,
        }
    }
}

impl Asked {
    fn wanted(&self, file: &Named) -> Wanted {
        let named = |files: &[Location]| files.iter().any(|name| Named::of(name) == *file);
        match self {
            Asked::Everything => Wanted::Read,
            Asked::Only(files) if named(files) => Wanted::Read,
            Asked::Only(_elsewhere) => Wanted::Skipped,
        }
    }
}

impl Named {
    fn of(file: &Location) -> Named {
        Named::new(file.display().to_string())
    }
}

impl Analysed {
    pub fn loaded(root: &Location, reaching: Reaching) -> Result<Analysed, Unloaded> {
        let cargo = CargoConfig { sysroot: reaching.sysroot(), all_targets: true, ..CargoConfig::default() };
        let load = LoadCargoConfig {
            load_out_dirs_from_check: false,
            with_proc_macro_server: ProcMacroServerChoice::Sysroot,
            prefill_caches: false,
            proc_macro_processes: 1,
            num_worker_threads: 1,
        };
        let loaded = load_workspace_at(root.as_ref(), &cargo, &load, &|_shown| {});
        let (db, vfs, _server) = loaded.map_err(|failed| Unloaded::at(root, &failed))?;
        Ok(Analysed { db, vfs })
    }

    #[must_use]
    pub fn graphed(&self, asked: &Asked) -> Graphed {
        let sema = Semantics::new(&self.db);
        let local = Crate::all(&self.db).into_iter().filter(|krate| krate.origin(&self.db).is_local());
        let rooted = local.flat_map(|krate| self.files(&sema, krate, asked)).collect::<BTreeMap<Named, Rooted>>();
        Graphed { rooted }
    }

    fn files(&self, sema: &Semantics<'_, RootDatabase>, krate: Crate, asked: &Asked) -> BTreeMap<Named, Rooted> {
        let shown = krate.display_name(&self.db).map(|name| Named::new(name.to_string()));
        let krate_name = shown.unwrap_or_else(|| Named::new(String::new()));
        let read = krate.modules(&self.db).into_iter().filter_map(|module| {
            let file = module.definition_source_file_id(&self.db).original_file(&self.db);
            let path = self.vfs.file_path(file.file_id(&self.db)).as_path()?.to_string();
            let named = Named::new(path);
            match asked.wanted(&named) {
                Wanted::Read => Some(Filed { rooted: self.edges(sema, module, &krate_name), file: named }),
                Wanted::Skipped => None,
            }
        });
        read.fold(BTreeMap::new(), Analysed::gathered)
    }

    fn gathered(mut rooted: BTreeMap<Named, Rooted>, found: Filed) -> BTreeMap<Named, Rooted> {
        let held = rooted.entry(found.file).or_default();
        held.edges.extend(found.rooted.edges);
        rooted
    }

    fn edges(&self, _sema: &Semantics<'_, RootDatabase>, module: Module, krate: &Named) -> Rooted {
        let edges = module.impl_defs(&self.db).into_iter().filter_map(|implemented| {
            let written = implemented.trait_(&self.db)?;
            let adt = implemented.self_ty(&self.db).as_adt()?;
            let named = |text: String| Node { krate: krate.clone(), name: Named::new(text) };
            Some(Edged {
                ty: named(adt.name(&self.db).as_str().to_owned()),
                implements: named(written.name(&self.db).as_str().to_owned()),
                wiring: Wiring::Written,
            })
        });
        Rooted { edges: edges.collect() }
    }
}

impl Graphed {
    #[must_use]
    pub fn joined(self, cached: Graphed) -> Graphed {
        let mut rooted = cached.rooted;
        rooted.extend(self.rooted);
        Graphed { rooted }
    }

    #[must_use]
    pub fn kept(&self, files: &[Location]) -> Graphed {
        let wanted = Asked::Only(files.to_vec());
        let held = self.rooted.iter().filter(|(file, _rooted)| wanted.wanted(file) == Wanted::Read);
        Graphed { rooted: held.map(|(file, rooted)| (file.clone(), rooted.clone())).collect() }
    }

    #[must_use]
    pub fn files(&self) -> Vec<Location> {
        self.rooted.keys().map(|named| Location::from(named.inner().as_str())).collect()
    }

    #[must_use]
    pub fn implemented(&self) -> BTreeSet<Node> {
        self.rooted.values().flat_map(|rooted| rooted.edges.iter().map(|edge| edge.implements.clone())).collect()
    }
}
