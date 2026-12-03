use std::collections::{BTreeMap, BTreeSet};

use design_messages::Trailered;
use file_ports::Location;
use grammar::detail::Cited;
use grammar::repository::SpecTrailer;
use newtype::{Ours, Wrapping};
use transcript_ports::{Trigger, WorkingDirectory};

use crate::cli::request::Given;
use crate::cli::request::cited::Detail;
use crate::cli::request::spec::{Entry, Lane, Spec, Status};

#[derive(Ours, serde::Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    Core(Detail),
    Secondary(Detail),
    Thesis(Detail),
    Unspecced(Detail),
    Discussion,
    Overhead,
}

#[derive(Debug)]
struct Signed {
    root: WorkingDirectory,
    detail: Detail,
}

#[derive(Debug, Default)]
pub struct Places {
    signed: Vec<Signed>,
}

impl Places {
    pub fn of(rows: &[Trailered]) -> Places {
        let cited: BTreeMap<&WorkingDirectory, Vec<Detail>> = rows.iter().fold(BTreeMap::new(), |mut cited, row| {
            let trailers = SpecTrailer::each(row.target().read());
            let details = trailers.iter().flat_map(|trailer| Cited::each(trailer.value())).map(Detail::from);
            cited.entry(row.place()).or_insert_with(Vec::new).extend(details);
            cited
        });
        let signed = cited.into_iter().filter_map(|(root, details)| {
            let cited_most = |detail: &&Detail| details.iter().filter(|other| other == detail).count();
            let most = details.iter().max_by_key(cited_most)?;
            Some(Signed { root: root.clone(), detail: most.clone() })
        });
        Places { signed: signed.collect() }
    }

    pub fn files(&self) -> BTreeSet<Given> {
        self.signed.iter().map(|place| Given::default().spec(place.detail.project())).collect()
    }

    pub fn valued(&self, place: Option<&WorkingDirectory>, trigger: Option<Trigger>, specs: &[Spec]) -> Value {
        let within = |signed: &&Signed| {
            place.is_some_and(|here| {
                Location::from(here.inner().as_str()).under(&Location::from(signed.root.inner().as_str())).is_some()
            })
        };
        let deepest = self.signed.iter().filter(within).max_by_key(|signed| signed.root.inner().len());
        let detail = deepest.map(|signed| &signed.detail);
        match (trigger, detail) {
            (Some(Trigger::Owner | Trigger::HookBlock | Trigger::Notification | Trigger::Peer) | None, Some(cited)) => {
                Places::laned(cited, specs)
            }
            (Some(Trigger::Owner), None) => Value::Discussion,
            (Some(Trigger::Spawned | Trigger::Continued | Trigger::Tick), _)
            | (Some(Trigger::HookBlock | Trigger::Notification | Trigger::Peer) | None, None) => Value::Overhead,
        }
    }

    pub fn closed(value: &Value, specs: &[Spec]) -> Option<Status> {
        let Value::Core(detail) = value else { return None };
        specs.iter().find_map(|spec| spec.entry(detail)).map(Entry::status).filter(|status| *status == Status::Done)
    }

    fn laned(detail: &Detail, specs: &[Spec]) -> Value {
        let entry = specs.iter().find_map(|spec| spec.entry(detail));
        match entry.map(Entry::lane) {
            Some(Lane::Core) => Value::Core(detail.clone()),
            Some(Lane::Secondary) => Value::Secondary(detail.clone()),
            Some(Lane::Thesis) => Value::Thesis(detail.clone()),
            None => Value::Unspecced(detail.clone()),
        }
    }
}
