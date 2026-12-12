use std::time::Duration;

use console_ports::Shown;
use invariants::{invariant, invariants};
use machine::{Answerer, Driven, Ended, Next, Played, Say, State, Tape};
use newtype::{Newtype, Ours, Serialize, Wrapping};
use timer_ports::{Deadline, Due, Elapsed, Pause, Timeout, Wall};

use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::Encoded;
use crate::cli::uttered::Uttered;

invariants! {
    enum Invariant {
        SlicedFitsTheSlice => "a pause is clamped to the slice, a u32, so the seconds it waits fit a u32",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waiting {
    Until(Wall),
    For(Timeout),
}

#[derive(Clone, Copy, Debug)]
struct Watch {
    deadline: Deadline,
    told: Wall,
    start: Wall,
}

#[derive(Next, Debug)]
enum Watched {
    Passed(Ended<Result<Uttered, Failure>>),
    Telling(Telling),
    Pausing(Pausing),
}

#[derive(Newtype, Serialize, Clone, Copy, Debug)]
struct Seconds(u64);

#[derive(Ours, serde::Serialize, Clone, Copy, Debug)]
struct Left {
    left: Seconds,
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug)]
struct Waited {
    waited: Seconds,
}

impl Waiting {
    pub fn waited<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Uttered, Failure>> {
        let start = tape.now();
        let deadline = match self {
            Waiting::Until(wall) => Deadline::new(wall),
            Waiting::For(span) => Deadline::after(start, span),
        };
        Watch { deadline, told: start, start }.watched(start).driven(tape)
    }
}

#[derive(State, Debug)]
#[state(Next = Pausing, by = Watch::telling)]
struct Telling {
    #[asks]
    said: Say,
    pause: Pause,
    watch: Watch,
}

#[derive(State, Debug)]
#[state(Next = Watched, by = Watch::pausing)]
struct Pausing {
    #[asks]
    pause: Pause,
    watch: Watch,
}

impl Watch {
    const SLICE: u32 = 60;
    const PROGRESS: Timeout = Timeout::new(20 * 60);

    fn watched(self, now: Wall) -> Watched {
        match self.deadline.due(now) {
            Due::Passed => {
                let waited = Waited { waited: Seconds::of(now.since(self.start)) };
                let said = Shown::said(format!("{}\n", Encoded::lines([&waited]).read()));
                Watched::Passed(Ended(Ok(Uttered::new(said, Ok(Outcome::Waited)))))
            }
            Due::Pending => {
                let left = self.deadline.inner().since(now);
                let seconds = Duration::from(left).as_secs().clamp(1, u64::from(Self::SLICE));
                let sliced = invariant!(holding u32::try_from(seconds), Invariant::SlicedFitsTheSlice);
                let pause = Pause::new(sliced);
                match Deadline::new(self.told).due(now) {
                    Due::Passed => {
                        let said = Say(Encoded::lines([&Left { left: Seconds::of(left) }]));
                        Watched::Telling(Telling { said, pause, watch: self })
                    }
                    Due::Pending => Watched::Pausing(Pausing { pause, watch: self }),
                }
            }
        }
    }

    fn telling(Telling { pause, watch, .. }: Telling, now: Wall) -> Pausing {
        Pausing { pause, watch: Watch { told: now.after(Elapsed::from(Watch::PROGRESS)), ..watch } }
    }

    fn pausing(Pausing { watch, .. }: Pausing, now: Wall) -> Watched {
        watch.watched(now)
    }
}

impl Seconds {
    fn of(span: Elapsed) -> Seconds {
        Seconds(Duration::from(span).as_secs())
    }
}
