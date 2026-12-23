mod connected;

use digest_ports::Digested;
use file_ports::{Location, Text};
use rusqlite::Connection;
use rusqlite::config::DbConfig;
use store_ports::{Batch, Query, Schema, Sql, StoreFailure};

use super::failed::{Unbuilt, Unexecuted, Unopened};
use connected::Connected;

#[derive(Debug)]
pub(super) struct Opened(Connection);

#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[display("{_0:08x}")]
struct Stamp(i32);

#[derive(Clone, Copy, Debug)]
pub(super) struct Stamped {
    sql: Sql,
    stamp: Stamp,
}

impl From<Sql> for Stamp {
    fn from(sql: Sql) -> Stamp {
        Stamp(i32::from(Digested::of(&Text::told(&sql))))
    }
}

impl Stamped {
    pub(super) fn of<S: Schema>() -> Stamped {
        Stamped { sql: S::sql(), stamp: Stamp::from(S::sql()) }
    }

    pub(super) fn shelved(&self, directory: &Location) -> Location {
        directory.join(self.stamp.to_string())
    }
}

impl Opened {
    pub(super) fn filed(path: &Location, schema: Stamped) -> Result<Opened, StoreFailure> {
        Opened::current(Connection::open(path).map_err(Unopened::from)?, schema)
    }

    pub(super) fn fresh(schema: Stamped) -> Result<Opened, StoreFailure> {
        Opened::current(Connection::open_in_memory().map_err(Unopened::from)?, schema)
    }

    fn current(unsettled: Connection, schema: Stamped) -> Result<Opened, StoreFailure> {
        let opened = Opened(unsettled);
        let Opened(connection) = &opened;
        let settings = "PRAGMA foreign_keys = ON; PRAGMA synchronous = OFF; PRAGMA journal_mode = WAL;";
        connection.execute_batch(settings).map_err(Unopened::from)?;
        connection.set_prepared_statement_cache_capacity(100);
        let stamped = connection.pragma_query_value(None, "user_version", |row| row.get(0)).map(Stamp);
        let stale = stamped.map_err(Unopened::from)? != schema.stamp;
        let emptied = stale.then(|| {
            connection.set_db_config(DbConfig::SQLITE_DBCONFIG_RESET_DATABASE, true)?;
            connection.execute_batch("VACUUM;")?;
            connection.set_db_config(DbConfig::SQLITE_DBCONFIG_RESET_DATABASE, false)
        });
        emptied.transpose().map_err(Unbuilt::from)?;
        let built = stale.then(|| {
            opened.settled(|| {
                connection.execute_batch(schema.sql.into()).map_err(Unbuilt::from)?;
                connection.pragma_update(None, "user_version", schema.stamp.0).map_err(Unbuilt::from)?;
                Ok::<(), StoreFailure>(())
            })
        });
        built.transpose()?;
        Ok(opened)
    }

    pub(super) fn read<Q: Query>(&self, query: Q) -> Result<Q::Rows, StoreFailure> {
        query.rows(&mut Connected::from(&self.0))
    }

    pub(super) fn transacted<B: Batch>(&self, batch: B) -> Result<B::Done, B::Failure> {
        self.settled(|| batch.written(&mut Connected::from(&self.0)))
    }

    fn settled<Done, Failure: From<StoreFailure>>(
        &self,
        writing: impl FnOnce() -> Result<Done, Failure>,
    ) -> Result<Done, Failure> {
        let transaction = self.0.unchecked_transaction().map_err(Unexecuted::from).map_err(StoreFailure::from)?;
        let written = writing()?;
        transaction.commit().map_err(Unexecuted::from).map_err(StoreFailure::from)?;
        Ok(written)
    }
}
