pub(super) mod answers;
mod boundary;
pub(super) mod plot;
mod release;
mod reply;
pub(super) mod tree;
mod unroll;

use console_ports::Heard;
use json_ports::{Decode, Json};
use machine::{Answerer, Driven, Edge, Ended, Tape};
use newtype::Wrapping;

use super::Ground;
use crate::HookEvent;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use boundary::{Installing, Stopping};
use release::Used;
use reply::Reply;
use unroll::Running;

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
    ) -> Option<Result<Uttered, Failure>> {
        let input = heard.cloned().ok_or(Failure::Usage);
        match self {
            Hooked::Install => Installing.take(ground).driven(tape),
            Hooked::On(HookEvent::Stop) => Hooked::replied::<Stopping, A>(input, ground, tape),
            Hooked::On(HookEvent::PreToolUse) => Hooked::replied::<Running, A>(input, ground, tape),
            Hooked::On(HookEvent::PostToolUse) => Hooked::replied::<Used, A>(input, ground, tape),
        }
    }

    fn replied<'ground, H, A: Answerer>(
        input: Result<Heard, Failure>,
        ground: &'ground Ground,
        tape: Tape<'_, A>,
    ) -> Option<Result<Uttered, Failure>>
    where
        H: Decode + Edge<&'ground Ground, Next: Driven<Ended = Result<Reply, Failure>>>,
    {
        match input.and_then(|heard| Json::read::<H>(heard.inner()).map_err(Failure::Unheard)) {
            Ok(hook) => hook.take(ground).driven(tape).map(|replied| replied?.uttered()),
            Err(failure) => Ended::new(Err(failure)).driven(tape),
        }
    }
}
