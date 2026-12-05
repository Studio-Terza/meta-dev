pub(super) mod answers;
mod boundary;
mod bounds;
mod brief;
pub(super) mod brute;
mod cites;
mod release;
mod reply;
mod subagent;
pub(super) mod tree;
mod unroll;

use console_ports::Heard;
use machine::{Answerer, Driven, Ended, Played, Tape};

use super::Ground;
use crate::HookEvent;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use boundary::{Settings, Stopping};
use release::Used;
use reply::Hook;
use subagent::Finishing;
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
        tape: Tape<A>,
    ) -> Played<Result<Uttered, Failure>> {
        let input = heard.cloned().ok_or(Failure::Usage);
        match self {
            Hooked::Install => Settings::installed(ground, tape),
            Hooked::On(HookEvent::Stop) => Hooked::replied::<Stopping, A>(input, ground, tape),
            Hooked::On(HookEvent::SubagentStop) => Hooked::replied::<Finishing, A>(input, ground, tape),
            Hooked::On(HookEvent::PreToolUse) => Hooked::replied::<Running, A>(input, ground, tape),
            Hooked::On(HookEvent::PostToolUse) => Hooked::replied::<Used, A>(input, ground, tape),
        }
    }

    fn replied<H: Hook, A: Answerer>(
        input: Result<Heard, Failure>,
        ground: &Ground,
        tape: Tape<A>,
    ) -> Played<Result<Uttered, Failure>> {
        match input.and_then(H::heard) {
            Ok(hook) => hook.answered(ground, tape).map(|replied| replied?.uttered()),
            Err(failure) => Ended(Err(failure)).driven(tape),
        }
    }
}
