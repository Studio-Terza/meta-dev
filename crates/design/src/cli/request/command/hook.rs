pub(super) mod answers;
mod asking;
mod boundary;
mod cites;
mod release;
mod reply;
pub(super) mod tree;
mod unroll;

use file_ports::Text;
use machine::{Answerer, Driven, Ended, Played, Tape};

use super::Ground;
use crate::HookEvent;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use boundary::{Settings, Stopping};
use release::Used;
use reply::Hook;
use unroll::Running;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hooked {
    Install,
    On(HookEvent),
}

impl Hooked {
    pub fn answered<A: Answerer>(
        self,
        heard: Option<&Text>,
        ground: &Ground,
        tape: Tape<A>,
    ) -> Played<Result<Uttered, Failure>> {
        let input = heard.cloned().ok_or(Failure::Usage);
        match self {
            Hooked::Install => Settings::installed(ground, tape),
            Hooked::On(HookEvent::Stop) => Hooked::replied::<Stopping, A>(input, ground, tape),
            Hooked::On(HookEvent::PreToolUse) => Hooked::replied::<Running, A>(input, ground, tape),
            Hooked::On(HookEvent::PostToolUse) => Hooked::replied::<Used, A>(input, ground, tape),
        }
    }

    fn replied<H: Hook, A: Answerer>(
        input: Result<Text, Failure>,
        ground: &Ground,
        tape: Tape<A>,
    ) -> Played<Result<Uttered, Failure>> {
        match input.and_then(H::heard) {
            Ok(hook) => hook.answered(ground, tape).map(|replied| replied?.uttered()),
            Err(failure) => Ended(Err(failure)).driven(tape),
        }
    }
}
