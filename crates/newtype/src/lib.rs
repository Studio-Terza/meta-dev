mod boundary;
mod ignored;

pub use boundary::{Checked, Guarded, Newtype, Wrapping, kind};
pub use ignored::Ignored;
pub use invariants::Ignoring;
pub use variant_ports::Enumerated;
