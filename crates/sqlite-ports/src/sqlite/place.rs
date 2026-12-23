use file_ports::{Files, Location, Naming, Renaming, Text};
use invariants::Ignoring;
use number_ports::Count;
use store_ports::StoreFailure;
use timer_ports::{Due, Timeout, Wall};
use toml_derive::Configured;
use toml_ports::Configured;

use super::ignored::Ignored;
use super::opened::{Opened, Stamped};

#[derive(Debug)]
pub(super) enum Place<F> {
    File(Filed<F>),
    Memory,
}

#[derive(Debug)]
pub(super) struct Filed<F> {
    named: Location,
    shelf: Location,
    own: Location,
    store: Location,
    files: F,
}

#[derive(derive_more::Display, Clone, Copy, Debug)]
enum Sibling {
    #[display("-wal")]
    Journal,
    #[display("-shm")]
    Shared,
}

#[derive(Configured, serde::Deserialize, Clone, Copy, Debug)]
#[configured("place.toml")]
struct Patience {
    unused: Timeout,
}

impl<F: Files> Place<F> {
    pub(super) fn opened(&self, schema: Stamped) -> Result<Opened, StoreFailure> {
        match self {
            Place::File(filed) => {
                filed.pruned(Wall::now());
                filed.files.create_directories(&filed.own).map_err(StoreFailure::Directory)?;
                Opened::filed(&filed.store, schema)
            }
            Place::Memory => Opened::fresh(schema),
        }
    }
}

impl<F: Files> Filed<F> {
    pub(super) fn new(named: Location, schema: Stamped, files: F) -> Filed<F> {
        let shelf = named.renamed(&Renaming::Extension(Text::default()));
        let own = schema.shelved(&shelf);
        let store = own.join(named.name(Naming::Whole).unwrap_or_default());
        Filed { named, shelf, own, store, files }
    }

    fn pruned(&self, now: Wall) {
        let others = self.listed(&self.shelf).into_iter().filter(|other| *other != self.own);
        let suffixed = |beside: Sibling| self.named.renamed(&Renaming::Suffix(Text::told(&beside)));
        let siblings = [Sibling::Journal, Sibling::Shared].map(suffixed);
        let unshelved: Vec<Location> = [self.named.clone()].into_iter().chain(siblings).collect();
        let beside = match self.unused(&unshelved, now) {
            Due::Passed => unshelved,
            Due::Pending => Vec::new(),
        };
        let stale = others.filter(|other| self.unused(&self.listed(other), now) == Due::Passed).chain(beside);
        let _pruned: Count = Count::of(stale.map(|gone| self.files.remove(&gone).ignoring(Ignored::Unpruned)));
    }

    fn listed(&self, folder: &Location) -> Vec<Location> {
        self.files.entries(folder).ignoring(Ignored::Unshelved).unwrap_or_default()
    }

    fn unused(&self, files: &[Location], now: Wall) -> Due {
        let stamps = files.iter().filter_map(|file| self.files.stamps(file).ignoring(Ignored::Unshelved));
        let last = stamps.map(|stamped| Wall::from(stamped.touched)).max();
        let patience = Patience::configured().ignoring(Ignored::Unlimited);
        last.zip(patience)
            .map_or(Due::Pending, |(touched, Patience { unused })| Due::within(now.since(touched), unused))
    }
}
