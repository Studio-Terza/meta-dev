mod boundary;

use transcript_ports::Body;

#[derive(Clone, Copy, Debug)]
pub struct Overruns;

#[derive(Debug)]
pub struct Overran(Vec<Body>);

impl From<Vec<Body>> for Overran {
    fn from(tasks: Vec<Body>) -> Overran {
        Overran(tasks)
    }
}
