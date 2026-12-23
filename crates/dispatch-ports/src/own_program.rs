use port_core::Serve;

use crate::call::Own;
use crate::{Call, DispatchFailure, Ran, SystemShell};

#[derive(Clone, Copy, Debug)]
pub struct OwnProgram;

impl Serve<Call> for OwnProgram {
    fn ask(&self, call: Call) -> Result<Ran, DispatchFailure> {
        SystemShell.ask(Call::try_from(Own::new(call))?)
    }
}
