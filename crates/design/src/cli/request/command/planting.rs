use design_messages::{OwnerHistory, Said};
use file_ports::Text;
use json_ports::Json;
use machine::{Boxed, Edge, Ended, Fetch, Make, Next, Refusal, State, Write, Written};
use newtype::Wrapping;

use super::super::{Ground, Kept, Place};
use super::hook::tree::{Building, Census, Grove, Planted};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;

#[derive(Debug)]
pub struct Plant;

#[derive(Next, Debug)]
pub enum Planting {
    Building(Boxed<Building<Filing>>),
    Writing(Writing),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Edge, Debug)]
#[edge(on = Planted, to = Planting, by = Filing::filed)]
pub struct Filing {
    file: Place,
}

impl Plant {
    pub fn begun(ground: &Ground) -> Gathering {
        let place = ground.kept(Kept::Agents);
        Gathering { owners: Fetch(OwnerHistory), scratch: Make(place.file()), place, file: ground.kept(Kept::Tree) }
    }
}

#[derive(State, Debug)]
#[state(Next = Planting, by = Plant::gathering)]
pub struct Gathering {
    #[asks]
    owners: Fetch<OwnerHistory>,
    #[asks]
    scratch: Make,
    place: Place,
    file: Place,
}

#[derive(State, Debug)]
#[state(Next = Ended<Result<Uttered, Failure>>, by = Plant::writing)]
pub struct Writing {
    #[asks]
    write: Write,
    census: Census,
}

impl Plant {
    pub fn gathering(state: Gathering, owners: Result<Vec<Said>, Refusal>, made: Result<Written, Refusal>) -> Planting {
        let Gathering { place, file, .. } = state;
        match (owners, made) {
            (Ok(history), Ok(_made)) => {
                Planting::Building(Boxed::new(Grove::planted(&history, &place, Filing { file })))
            }
            (Err(refused), _) | (Ok(_), Err(refused)) => Planting::Ended(Ended(Err(Failure::Refused(refused)))),
        }
    }

    pub fn writing(
        Writing { census, .. }: Writing,
        written: Result<Written, Refusal>,
    ) -> Ended<Result<Uttered, Failure>> {
        Ended(written.map_err(Failure::Refused).map(|_written| Uttered::new(census.shown(), Ok(Outcome::Planted))))
    }
}

impl Filing {
    fn filed(self, planted: Planted) -> Planting {
        match planted.unread().summed().into_inner() {
            0 => {
                let tree = planted.tree();
                let census = tree.census();
                match Json::Compact.written(&tree) {
                    Ok(json) => Planting::Writing(Writing { write: Write(self.file.file(), Text::new(json)), census }),
                    Err(unrendered) => Planting::Ended(Ended(Err(Failure::Unplanted(unrendered)))),
                }
            }
            _failed => Planting::Ended(Ended(Err(Failure::Unbuilt))),
        }
    }
}
