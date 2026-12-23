use std::cmp::Ordering;
use std::ops::Deref;
use std::sync::Arc;

use file_ports::Location;
use newtype_derive::{Display, Newtype};
use proc_macro2::Ident;

#[derive(Display, Debug)]
pub(crate) struct Shared<Held: ?Sized>(Arc<Held>);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Named(Shared<str>);

impl AsRef<str> for Named {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Named {
    fn from(spelled: &str) -> Named {
        Named(Shared(Arc::from(spelled)))
    }
}

impl From<&Location> for Named {
    fn from(path: &Location) -> Named {
        Named(Shared(Arc::from(path.to_string())))
    }
}

impl From<&Named> for Location {
    fn from(named: &Named) -> Location {
        Location::from(named.as_ref())
    }
}

impl From<&Ident> for Named {
    fn from(ident: &Ident) -> Named {
        Named(Shared(Arc::from(ident.to_string())))
    }
}

impl<Step> FromIterator<Step> for Shared<[Step]> {
    fn from_iter<Steps: IntoIterator<Item = Step>>(steps: Steps) -> Shared<[Step]> {
        Shared(steps.into_iter().collect())
    }
}

impl<Held: ?Sized> Clone for Shared<Held> {
    fn clone(&self) -> Shared<Held> {
        Shared(Arc::clone(&self.0))
    }
}

impl<Held: ?Sized> Deref for Shared<Held> {
    type Target = Held;

    fn deref(&self) -> &Held {
        &self.0
    }
}

impl<Held: ?Sized + Ord> PartialEq for Shared<Held> {
    fn eq(&self, other: &Shared<Held>) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<Held: ?Sized + Ord> Eq for Shared<Held> {}

impl<Held: ?Sized + Ord> PartialOrd for Shared<Held> {
    fn partial_cmp(&self, other: &Shared<Held>) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<Held: ?Sized + Ord> Ord for Shared<Held> {
    fn cmp(&self, other: &Shared<Held>) -> Ordering {
        if Arc::ptr_eq(&self.0, &other.0) { Ordering::Equal } else { self.0.cmp(&other.0) }
    }
}
