mod boundary;

use std::fmt;

use port_derive::Op;
use transcript_ports::Body;

#[derive(Clone, Copy, Debug, Op)]
pub struct Overruns;

#[derive(Debug, Default, Op)]
pub struct Overran(Vec<Body>);

impl FromIterator<Body> for Overran {
    fn from_iter<Tasks: IntoIterator<Item = Body>>(tasks: Tasks) -> Overran {
        Overran(tasks.into_iter().collect())
    }
}

impl fmt::Display for Overran {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.iter().map(ToString::to_string).collect::<Vec<String>>().join(", "))
    }
}
