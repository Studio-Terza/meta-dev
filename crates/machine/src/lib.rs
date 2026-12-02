extern crate self as machine;

mod keyed;
mod state;

pub use derive::{Edge, Keyed, Next, Request, State};
pub use keyed::{Absent, Edge, Keyed};
pub use state::{Answered, Asked, Driven, Ended, Fanned, Played, Request, Say, State, Step, Tape};
