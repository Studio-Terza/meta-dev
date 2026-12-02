use design_messages::StreamSchema;
use newtype::Wrapping;
use store_ports::Opens;

use super::place::Place;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Persistence {
    File,
    DryRun,
}

impl Persistence {
    pub fn opened<O: Opens>(self, place: Place, opens: &O) -> O::Store {
        match self {
            Persistence::File => opens.file::<StreamSchema>(place.into_inner()),
            Persistence::DryRun => opens.in_memory::<StreamSchema>(),
        }
    }
}
