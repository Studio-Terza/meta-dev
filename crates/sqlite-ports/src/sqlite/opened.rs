mod connected;

use std::path::Path;

use digest_ports::Stamp;
use file_ports::{Location, Placed};
use rusqlite::Connection;
use rusqlite::config::DbConfig;
use store_ports::{Batch, Query, Schema, StoreFailure};

use super::failed::{Unbuilt, Unexecuted, Unopened};
pub(super) use connected::Connected;

#[derive(Debug)]
pub(super) struct Opened {
    connection: Connection,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Stamped {
    sql: &'static str,
    stamp: Stamp,
}

#[derive(Clone, Copy, Debug)]
struct Opening;

impl Placed for Opening {
    type Found = rusqlite::Result<Connection>;

    fn placed(self, at: &Path) -> rusqlite::Result<Connection> {
        Connection::open(at)
    }
}

impl Stamped {
    pub(super) fn of<S: Schema>() -> Stamped {
        Stamped { sql: S::SQL, stamp: Stamp::of(S::SQL) }
    }

    pub(super) fn shelved(&self, directory: &Location) -> Location {
        directory.join(format!("{:08x}", self.stamp))
    }
}

impl Opened {
    const SETTINGS: &'static str = "PRAGMA foreign_keys = ON; PRAGMA synchronous = OFF; PRAGMA journal_mode = WAL;";
    const STAMP: &'static str = "user_version";
    const EMPTIED: &'static str = "VACUUM;";
    const BUSY: std::time::Duration = std::time::Duration::from_secs(5);
    const STATEMENTS: usize = 100;

    pub(super) fn filed(path: &Location, schema: Stamped) -> Result<Opened, StoreFailure> {
        let opened = Opened::configured(path.place(Opening).map_err(Unopened::from)?)?;
        let stored = opened.connection.pragma_query_value(None, Self::STAMP, |row| row.get(0));
        if stored.map(Stamp::stored).map_err(Unopened::from)? == schema.stamp {
            Ok(opened)
        } else {
            let connection = &opened.connection;
            connection.set_db_config(DbConfig::SQLITE_DBCONFIG_RESET_DATABASE, true).map_err(Unbuilt::from)?;
            connection.execute_batch(Self::EMPTIED).map_err(Unbuilt::from)?;
            connection.set_db_config(DbConfig::SQLITE_DBCONFIG_RESET_DATABASE, false).map_err(Unbuilt::from)?;
            opened.stamped(schema)
        }
    }

    pub(super) fn fresh(schema: Stamped) -> Result<Opened, StoreFailure> {
        Opened::configured(Connection::open_in_memory().map_err(Unopened::from)?)?.stamped(schema)
    }

    pub(super) fn read<Q: Query>(&self, query: Q) -> Result<Q::Rows, StoreFailure> {
        query.rows(&mut Connected::over(&self.connection))
    }

    pub(super) fn transacted<B: Batch>(&self, batch: B) -> Result<B::Done, B::Failure> {
        self.settled(|connection| batch.written(&mut Connected::over(connection)))
    }

    fn configured(connection: Connection) -> Result<Opened, StoreFailure> {
        connection.execute_batch(Self::SETTINGS).map_err(Unopened::from)?;
        connection.busy_timeout(Self::BUSY).map_err(Unopened::from)?;
        connection.set_prepared_statement_cache_capacity(Self::STATEMENTS);
        Ok(Opened { connection })
    }

    fn stamped(self, schema: Stamped) -> Result<Opened, StoreFailure> {
        self.settled(|connection| {
            connection.execute_batch(schema.sql).map_err(Unbuilt::from)?;
            let stamping = format!("PRAGMA {} = {};", Self::STAMP, schema.stamp);
            connection.execute_batch(&stamping).map_err(Unbuilt::from)?;
            Ok::<(), StoreFailure>(())
        })?;
        Ok(self)
    }

    fn settled<Done, Failure: From<StoreFailure>>(
        &self,
        writing: impl FnOnce(&Connection) -> Result<Done, Failure>,
    ) -> Result<Done, Failure> {
        let transaction =
            self.connection.unchecked_transaction().map_err(Unexecuted::from).map_err(StoreFailure::from)?;
        let written = writing(&transaction)?;
        transaction.commit().map_err(Unexecuted::from).map_err(StoreFailure::from)?;
        Ok(written)
    }
}
