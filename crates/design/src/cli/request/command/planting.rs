use design_messages::{OwnerHistory, Said};
use machine::{Boxed, Edge, Ended, Fetch, Make, Request, State, Write};
use machine_derive::{Asking, Next};
use newtype::{Guarded, Wrapping};
use transcript_ports::Instant;

use super::super::Ground;
use super::hook::plot::Plot;
use super::hook::tree::{Census, Grove, Grown, Planted};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;

#[derive(Next, Debug)]
pub enum Planting {
    Growing(Boxed<Grown<Filing>>),
    Writing(Writing),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Debug)]
pub struct Filing {
    plot: Plot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rooting {
    Live,
    Measured,
}

impl Rooting {
    const CUTOFF: &'static str = "2026-11-28T08:27:00Z";

    fn rooted(self, history: Vec<Said>) -> Result<Vec<Said>, Failure> {
        match self {
            Rooting::Live => Ok(history),
            Rooting::Measured => {
                let cutoff = Instant::try_new(Rooting::CUTOFF.to_owned()).map_err(|_bad| Failure::Usage)?;
                let before = |said: &&Said| AsRef::<Instant>::as_ref(*said) < &cutoff;
                Ok(history.iter().filter(before).cloned().collect())
            }
        }
    }
}

impl Edge<&Ground> for Rooting {
    type Next = Gathering;

    fn take(self, ground: &Ground) -> Gathering {
        let plot = match self {
            Rooting::Live => Plot::live(ground),
            Rooting::Measured => Plot::measured(ground),
        };
        Gathering { owners: Fetch::new(OwnerHistory), scratch: plot.make(), plot, rooting: self }
    }
}

#[derive(Asking, Debug)]
pub struct Gathering {
    #[asks]
    owners: Fetch<OwnerHistory>,
    #[asks]
    scratch: Make,
    plot: Plot,
    rooting: Rooting,
}

#[derive(Asking, Debug)]
pub struct Writing {
    #[asks]
    write: Write,
    census: Census,
}

impl State for Gathering {
    type Next = Planting;

    fn next(self, GatheringAsks { owners, scratch: made }: <Self::Asks as Request>::Answer) -> Planting {
        let Gathering { plot, rooting, .. } = self;
        match (owners.map_err(Failure::Refused).and_then(|read| rooting.rooted(read)), made) {
            (Ok(history), Ok(_made)) => {
                let grove = Grove::new(history, plot.clone(), Filing { plot });
                Planting::Growing(Boxed::new(grove.take(Planted::seeded())))
            }
            (Err(failed), _) => Planting::Ended(Ended::new(Err(failed))),
            (Ok(_history), Err(refused)) => Planting::Ended(Ended::new(Err(Failure::Refused(refused)))),
        }
    }
}

impl State for Writing {
    type Next = Ended<Result<Uttered, Failure>>;

    fn next(self, written: <Self::Asks as Request>::Answer) -> Ended<Result<Uttered, Failure>> {
        let shown = self.census.shown();
        Ended::new(written.map_err(Failure::Refused).map(|_written| Uttered::new(shown, Ok(Outcome::Planted))))
    }
}

impl Edge<Planted> for Filing {
    type Next = Planting;

    fn take(self, planted: Planted) -> Planting {
        match *planted.unread().summed().inner() {
            0 => {
                let tree = planted.tree();
                let census = tree.census();
                match self.plot.written(&tree) {
                    Ok(write) => Planting::Writing(Writing { write, census }),
                    Err(unrendered) => Planting::Ended(Ended::new(Err(Failure::Unplanted(unrendered)))),
                }
            }
            _failed => Planting::Ended(Ended::new(Err(Failure::Unbuilt))),
        }
    }
}
