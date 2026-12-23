use std::thread;

use port_core::Serve;
use port_derive::{Ask, Real};

use crate::{Pause, Wall};

#[derive(Ask, Clone, Copy, Debug)]
#[ask(Answer = Wall)]
pub struct Now;

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Serve<Now> for SystemClock {
    fn ask(&self, _: Now) -> Wall {
        Wall::now()
    }
}

impl Serve<Pause> for SystemClock {
    fn ask(&self, pause: Pause) -> Wall {
        thread::sleep(pause.into());
        Wall::now()
    }
}
