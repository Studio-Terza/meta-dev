use file_ports::{Disk, Files, Location, Naming, Renaming};
use store_ports::StoreFailure;

use super::opened::{Opened, Stamped};

#[derive(Debug)]
pub(super) struct Filed {
    own: Location,
    store: Location,
    schema: Stamped,
}

impl Filed {
    pub(super) fn new(named: &Location, schema: Stamped) -> Filed {
        let own = schema.shelved(&named.renamed(Renaming::Extension("")));
        let store = own.join(named.name(Naming::Whole).unwrap_or_default());
        Filed { own, store, schema }
    }

    pub(super) fn opened(&self) -> Result<Opened, StoreFailure> {
        Disk.create_directories(&self.own).map_err(StoreFailure::Directory)?;
        Opened::filed(&self.store, self.schema)
    }
}
