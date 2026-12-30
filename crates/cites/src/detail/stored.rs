use std::collections::BTreeMap;

use pipeline::Measure;
use port_derive::Op;
use store_derive::{Columns, Statement};
use store_ports::{Fetches, Prepared, Query, Statement, StoreFailure, Written};

use super::{Detail, DetailNumber, Project};
use crate::{Cites, PullNumber};

#[derive(Clone, Copy, Debug, Op)]
pub struct PullDetails;

#[derive(Debug, Statement)]
#[statement(
    r#"
INSERT
  OR IGNORE INTO pull_details (pull, project, detail)
VALUES
  (?1, ?2, ?3)
"#
)]
struct CitedRow<'cited> {
    pull: PullNumber,
    project: &'cited Project,
    detail: DetailNumber,
}

#[derive(Debug, Columns)]
struct PulledRow {
    pull: PullNumber,
    project: Project,
    detail: DetailNumber,
}

#[derive(Debug, Statement)]
#[statement(
    r#"
SELECT
  pull,
  project,
  detail
FROM
  pull_details
"#,
    Row = PulledRow
)]
struct AllDetails;

impl Query for PullDetails {
    type Rows = BTreeMap<PullNumber, Vec<Detail>>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Self::Rows, StoreFailure> {
        let rows = statements.rows(AllDetails.prepared())?;
        let cited = rows.into_iter().map(|PulledRow { pull, project, detail }| (pull, Detail { project, detail }));
        Ok(BTreeMap::total(cited.map(|(pull, detail)| BTreeMap::from([(pull, vec![detail])]))))
    }
}

impl Cites {
    #[must_use]
    pub fn filed(&self, pull: PullNumber) -> Vec<Prepared<Written>> {
        let rows =
            self.0.iter().map(|cite| CitedRow { pull, project: &cite.detail.project, detail: cite.detail.detail });
        rows.map(|row| row.prepared()).collect()
    }
}
