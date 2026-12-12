use std::thread;

use port_core::{Pass, Serve};
use port_derive::{Ask, Op, Real};

use crate::{Pause, Wall};

#[derive(Op, Ask, Clone, Copy, Debug)]
#[ask(Answer = Wall)]
pub struct Now;

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Serve<Now> for SystemClock {
    fn served(&self, _pass: Pass<'_, Now>, _: Now) -> Wall {
        Wall::now()
    }
}

impl Serve<Pause> for SystemClock {
    fn served(&self, _pass: Pass<'_, Pause>, pause: Pause) -> Wall {
        thread::sleep(pause.into());
        Wall::now()
    }
}
