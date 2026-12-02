use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use invariants::Unpoisoned;

use crate::{Opens, Schema};

#[derive(Debug)]
pub struct Remembered<O: Opens> {
    opens: O,
    kept: Mutex<BTreeMap<Named, O::Store>>,
}

impl<O: Opens> Remembered<O> {
    pub fn new(opens: O) -> Remembered<O> {
        Remembered { opens, kept: Mutex::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named {
    path: PathBuf,
    schema: &'static str,
}

impl<O: Opens<Store: Clone>> Opens for Remembered<O> {
    type Store = O::Store;

    fn file<S: Schema>(&self, path: PathBuf) -> O::Store {
        let mut kept = self.kept.lock().unpoisoned();
        let named = kept.entry(Named { path, schema: S::SQL });
        named.or_insert_with(|| self.opens.in_memory::<S>()).clone()
    }

    fn in_memory<S: Schema>(&self) -> O::Store {
        self.opens.in_memory::<S>()
    }
}
