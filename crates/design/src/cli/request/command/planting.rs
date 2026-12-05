use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use file_ports::Text;
use json_ports::Json;
use machine::{Boxed, Edge, Ended, Fetch, Make, Next, Refusal, Write, Written, steps};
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

#[steps]
impl Plant {
    #[asks(owners: Fetch<OwnerHistory>, scratch: Make)]
    pub fn gathering(
        place: &Place,
        file: Place,
        owners: Result<Vec<Said>, Refusal>,
        made: Result<Written, Refusal>,
    ) -> Planting {
        match (owners, made) {
            (Ok(history), Ok(_made)) => {
                Planting::Building(Boxed::new(Grove::planted(&history, place, Filing { file })))
            }
            (Err(refused), _) | (Ok(_), Err(refused)) => Planting::Ended(Ended(Err(Failure::Refused(refused)))),
        }
    }

    #[asks(write: Write)]
    pub fn writing(census: Census, written: Result<Written, Refusal>) -> Ended<Result<Uttered, Failure>> {
        let shown = Shown::said(format!("planted {} rulings, {} of them ideals\n", census.nodes, census.ideals));
        Ended(written.map_err(Failure::Refused).map(|_written| Uttered::new(shown, Ok(Outcome::Planted))))
    }
}

impl Filing {
    fn filed(self, planted: Planted) -> Planting {
        let failed = planted.unread().failed();
        match failed.into_inner() {
            0 => {
                let tree = planted.tree();
                let census = tree.census();
                match Json::Compact.written(&tree) {
                    Ok(json) => Planting::Writing(Writing { write: Write(self.file.file(), Text::new(json)), census }),
                    Err(unrendered) => Planting::Ended(Ended(Err(Failure::Unplanted(unrendered)))),
                }
            }
            _failed => Planting::Ended(Ended(Err(Failure::Unread(failed)))),
        }
    }
}
