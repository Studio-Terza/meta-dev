mod answers;
mod boundary;
mod bounds;
mod brief;
mod cites;
mod release;
mod reply;
mod subagent;
mod unroll;

use console_ports::Heard;
use file_ports::Files;
use machine::{Driven, Ended, Played, Tape};
use store_ports::Store;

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
    pub fn answered<F: Files + Clone, S: Store>(
        self,
        heard: Option<&Heard>,
        ground: &Ground<'_, F, S>,
        tape: Tape<'_>,
    ) -> Played<Result<Uttered, Failure>> {
        let input = heard.cloned().ok_or(Failure::Usage);
        match self {
            Hooked::Install => Settings::installed(ground, tape),
            Hooked::On(HookEvent::Stop) => Hooked::replied::<Stopping, F, S>(input, ground, tape),
            Hooked::On(HookEvent::SubagentStop) => Hooked::replied::<Finishing, F, S>(input, ground, tape),
            Hooked::On(HookEvent::PreToolUse) => Hooked::replied::<Running, F, S>(input, ground, tape),
            Hooked::On(HookEvent::PostToolUse) => Hooked::replied::<Used, F, S>(input, ground, tape),
        }
    }

    fn replied<H: Hook, F: Files + Clone, S: Store>(
        input: Result<Heard, Failure>,
        ground: &Ground<'_, F, S>,
        tape: Tape<'_>,
    ) -> Played<Result<Uttered, Failure>> {
        match input.and_then(H::heard) {
            Ok(hook) => hook.answered(ground, tape).map(|replied| replied?.uttered()),
            Err(failure) => Ended(Err(failure)).driven(tape),
        }
    }
}
