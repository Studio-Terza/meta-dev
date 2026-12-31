mod boundary;
mod release;
mod reply;

use command::{Ruled, Typed};
use console_ports::Heard;
use json_ports::Json;
use machine::{Answerer, Driven, Edge, Tape};
use remember::Stopping;

use super::{Command, Ground};
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};
use boundary::Installing;
use release::Used;
use reply::Reply;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hooked {
    Install,
    On(HookEvent),
}

impl Hooked {
    pub fn answered<A: Answerer>(
        self,
        heard: Option<&Heard>,
        ground: &Ground,
        tape: Tape<'_, A>,
    ) -> Result<Uttered, Failure> {
        let input = heard.ok_or(Failure::Usage);
        match self {
            Hooked::Install => Command::ended(Installing.take(ground).driven(tape)),
            Hooked::On(HookEvent::Stop) => {
                let stopping = input?.decoded::<Json, Stopping>().map_err(Failure::Unheard)?;
                let told = Command::ended(stopping.answered(ground.places(), tape))?;
                let passed = Reply::Pass(Outcome::Hooked(HookEvent::Stop));
                told.map_or(passed, |reason| Reply::Block { reason }).uttered()
            }
            Hooked::On(HookEvent::PreToolUse) => Hooked::ruled(input?),
            Hooked::On(HookEvent::PostToolUse) => {
                let used = input?.decoded::<Json, Used>().map_err(Failure::Unheard)?;
                Command::ended(used.take(ground).driven(tape))?.uttered()
            }
        }
    }

    fn ruled(input: &Heard) -> Result<Uttered, Failure> {
        let ruled = Ruled::from(input.decoded::<Json, Typed>().map_err(Failure::Unheard)?);
        let outcome = match ruled {
            Ruled::Allowed => Outcome::Hooked(HookEvent::PreToolUse),
            Ruled::Refused(_) => Outcome::Blocked,
        };
        Ok(Uttered::new(ruled.shown().map_err(Failure::Render)?, Ok(outcome)))
    }
}
