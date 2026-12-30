pub(super) mod answers;
mod boundary;
pub(super) mod plot;
mod release;
mod reply;
pub(super) mod tree;

use command::{Ruled, Typed};
use console_ports::Heard;
use json_ports::{Decode, Json};
use machine::{Answerer, Driven, Edge, Tape};

use super::{Command, Ground};
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};
use boundary::{Installing, Stopping};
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
        let input = heard.cloned().ok_or(Failure::Usage);
        match self {
            Hooked::Install => Command::ended(Installing.take(ground).driven(tape)),
            Hooked::On(HookEvent::Stop) => Hooked::replied::<Stopping, A>(input, ground, tape),
            Hooked::On(HookEvent::PreToolUse) => Hooked::ruled(&input?, ground),
            Hooked::On(HookEvent::PostToolUse) => Hooked::replied::<Used, A>(input, ground, tape),
        }
    }

    fn ruled(input: &Heard, ground: &Ground) -> Result<Uttered, Failure> {
        let typed: Typed = input.decoded::<Json, Typed>().map_err(Failure::Unheard)?;
        let ruled = typed.take(&ground.scratch().ok_or(Failure::Usage)?);
        let outcome = match ruled {
            Ruled::Allowed => Outcome::Hooked(HookEvent::PreToolUse),
            Ruled::Refused(_) => Outcome::Blocked,
        };
        Ok(Uttered::new(ruled.shown().map_err(Failure::Render)?, Ok(outcome)))
    }

    fn replied<'ground, H, A: Answerer>(
        input: Result<Heard, Failure>,
        ground: &'ground Ground,
        tape: Tape<'_, A>,
    ) -> Result<Uttered, Failure>
    where
        H: Decode + Edge<&'ground Ground, Next: Driven<Ended = Result<Reply, Failure>>>,
    {
        let hook = input?.decoded::<Json, H>().map_err(Failure::Unheard)?;
        Command::ended(hook.take(ground).driven(tape))?.uttered()
    }
}
