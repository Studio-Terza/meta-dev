use file_ports::Text;
use port_core::Serve;

use super::{Call, Ran};
use crate::{DispatchFailure, SystemShell};

pub trait Built {
    fn built() -> Text;

    fn ran(&self, call: Call) -> Result<Ran, DispatchFailure> {
        SystemShell.ask(Call { program: Self::built(), ..call })
    }
}
