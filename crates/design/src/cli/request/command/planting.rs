use design_messages::{OwnerHistory, Said};
use file_ports::Text;
use json_ports::Json;
use machine::{Boxed, Ended, Fetch, Make, Refusal, Write, Written};
use machine_derive::{Edge, Next, State};
use newtype::Wrapping;
use transcript_ports::Instant;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rooting {
    Live,
    Measured,
}

impl Plant {
    const CUTOFF: &'static str = "2026-11-28T08:27:00Z";

    pub fn begun(ground: &Ground, rooting: Rooting) -> Gathering {
        let place = ground.kept(Kept::Agents);
        let file = match rooting {
            Rooting::Live => ground.kept(Kept::Tree),
            Rooting::Measured => ground.kept(Kept::Sapling),
        };
        Gathering { owners: Fetch(OwnerHistory), scratch: Make(place.file()), place, file, rooting }
    }

    fn rooted(rooting: Rooting, history: Vec<Said>) -> Result<Vec<Said>, Failure> {
        match rooting {
            Rooting::Live => Ok(history),
            Rooting::Measured => {
                let cutoff = Instant::try_new(Plant::CUTOFF.to_owned()).map_err(|_bad| Failure::Usage)?;
                let before = |said: &&Said| AsRef::<Instant>::as_ref(*said) < &cutoff;
                Ok(history.iter().filter(before).cloned().collect())
            }
        }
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
    rooting: Rooting,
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
        let Gathering { place, file, rooting, .. } = state;
        match (owners.map_err(Failure::Refused).and_then(|read| Plant::rooted(rooting, read)), made) {
            (Ok(history), Ok(_made)) => {
                Planting::Building(Boxed::new(Grove::planted(&history, &place, Filing { file })))
            }
            (Err(failed), _) => Planting::Ended(Ended(Err(failed))),
            (Ok(_history), Err(refused)) => Planting::Ended(Ended(Err(Failure::Refused(refused)))),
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
        match *planted.unread().summed().inner() {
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
