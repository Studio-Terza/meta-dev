mod connected;

use std::time::Duration;

use digest_ports::Digested;
use file_ports::{Location, Text};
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
    stamp: i32,
}

impl Stamped {
    pub(super) fn of<S: Schema>() -> Stamped {
        Stamped { sql: S::SQL, stamp: i32::from(Digested::of(&Text::from(S::SQL))) }
    }

    pub(super) fn shelved(&self, directory: &Location) -> Location {
        directory.join(format!("{:08x}", self.stamp))
    }
}

impl Opened {
    const SETTINGS: &'static str = "PRAGMA foreign_keys = ON; PRAGMA synchronous = OFF; PRAGMA journal_mode = WAL;";
    const STAMP: &'static str = "user_version";
    const EMPTIED: &'static str = "VACUUM;";
    const BUSY: Duration = Duration::from_secs(5);
    const STATEMENTS: usize = 100;

    pub(super) fn filed(path: &Location, schema: Stamped) -> Result<Opened, StoreFailure> {
        Opened::current(Connection::open(path).map_err(Unopened::from)?, schema)
    }

    pub(super) fn fresh(schema: Stamped) -> Result<Opened, StoreFailure> {
        Opened::current(Connection::open_in_memory().map_err(Unopened::from)?, schema)
    }

    fn current(connection: Connection, schema: Stamped) -> Result<Opened, StoreFailure> {
        connection.execute_batch(Self::SETTINGS).map_err(Unopened::from)?;
        connection.busy_timeout(Self::BUSY).map_err(Unopened::from)?;
        connection.set_prepared_statement_cache_capacity(Self::STATEMENTS);
        let stamp: i32 = connection.pragma_query_value(None, Self::STAMP, |row| row.get(0)).map_err(Unopened::from)?;
        let stale = stamp != schema.stamp;
        let emptied = stale.then(|| {
            connection.set_db_config(DbConfig::SQLITE_DBCONFIG_RESET_DATABASE, true)?;
            connection.execute_batch(Self::EMPTIED)?;
            connection.set_db_config(DbConfig::SQLITE_DBCONFIG_RESET_DATABASE, false)
        });
        emptied.transpose().map_err(Unbuilt::from)?;
        let opened = Opened { connection };
        let built = stale.then(|| {
            opened.settled(|written| {
                written.execute_batch(schema.sql).map_err(Unbuilt::from)?;
                written.pragma_update(None, Self::STAMP, schema.stamp).map_err(Unbuilt::from)?;
                Ok::<(), StoreFailure>(())
            })
        });
        built.transpose()?;
        Ok(opened)
    }

    pub(super) fn read<Q: Query>(&self, query: Q) -> Result<Q::Rows, StoreFailure> {
        query.rows(&mut Connected::over(&self.connection))
    }

    pub(super) fn transacted<B: Batch>(&self, batch: B) -> Result<B::Done, B::Failure> {
        self.settled(|connection| batch.written(&mut Connected::over(connection)))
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
