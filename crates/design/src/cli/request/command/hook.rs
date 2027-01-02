mod boundary;
mod reply;

use command::{Ruled, Typed};
use console_ports::{Heard, Shown};
use json_ports::Json;
use machine::{Answerer, Driven};
use remember::Stopping;
use spec::Edit;

use super::Ground;
use crate::cli::failure::Failure;
use crate::hook_event::HookEvent;
pub use boundary::Installing;
use reply::Reply;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hooked {
    Install,
    On(HookEvent),
}

impl Hooked {
    pub fn answered(self, heard: Option<&Heard>, ground: &Ground, answers: &impl Answerer) -> Result<Shown, Failure> {
        let input = heard.ok_or(Failure::Usage);
        match self {
            Hooked::Install => ground.installing().driven(answers),
            Hooked::On(HookEvent::Stop) => {
                let stopping = input?.decoded::<Json, Stopping>().map_err(Failure::Unheard)?;
                Reply::blocking(stopping.answered(ground.places(), answers)?)
            }
            Hooked::On(HookEvent::PreToolUse) => {
                let typed = input?.decoded::<Json, Typed>().map_err(Failure::Unheard)?;
                Ruled::from(typed).shown().map_err(Failure::Render)
            }
            Hooked::On(HookEvent::PostToolUse) => {
                let edit = input?.decoded::<Json, Edit>().map_err(Failure::Unheard)?;
                let misread = ground.reread(edit, answers)?.map(|misread| Json::Compact.written(&misread));
                Reply::blocking(misread.transpose().map_err(Failure::Render)?.map(Shown::said))
            }
        }
    }
}
