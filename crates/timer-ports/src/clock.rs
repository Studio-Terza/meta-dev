use std::thread;

use port_core::{Pass, Real, port};

use crate::{Pause, Wall};

#[port]
pub trait Clock {
    fn now(&self) -> Wall;

    fn paused(&self, pause: Pause) -> Wall;
}

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct SystemClock;

#[derive(Clone, Copy, Debug)]
pub struct Frozen {
    at: Wall,
}

impl Frozen {
    #[must_use]
    pub const fn at(at: Wall) -> Frozen {
        Frozen { at }
    }
}

impl ClockFiller for Frozen {
    fn now(&self, _pass: Pass<'_, clock_ops::Now>) -> Wall {
        self.at
    }

    fn paused(&self, _pass: Pass<'_, clock_ops::Paused>, _pause: Pause) -> Wall {
        self.at
    }
}

impl ClockFiller for SystemClock {
    fn now(&self, _pass: Pass<'_, clock_ops::Now>) -> Wall {
        Wall::now()
    }

    fn paused(&self, _pass: Pass<'_, clock_ops::Paused>, pause: Pause) -> Wall {
        thread::sleep(pause.into());
        Wall::now()
    }
}
