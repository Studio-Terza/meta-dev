use std::io;
use std::num::NonZeroU32;
use std::process::Child;

use newtype_derive::Display;

use crate::DispatchFailure;

#[derive(Display, Clone, Copy, Debug)]
pub(crate) struct Pid(NonZeroU32);

impl TryFrom<&Child> for Pid {
    type Error = DispatchFailure;

    fn try_from(child: &Child) -> Result<Pid, DispatchFailure> {
        let id = NonZeroU32::try_from(child.id());
        id.map(Pid).map_err(|zero| DispatchFailure::Spawn(io::Error::other(zero)))
    }
}
