use std::iter;
use std::ops::ControlFlow;

pub struct Walk;

pub struct Other;

impl Walk {
    pub fn walked(start: u8) -> u8 {
        let walked = iter::repeat(()).try_fold(start, |at, ()| ControlFlow::Continue(at));
        match walked {
            ControlFlow::Break(reached) | ControlFlow::Continue(reached) => reached,
        }
    }
}

pub fn loose(start: u8) -> u8 {
    let loose = iter::repeat(()).try_fold(start, |at, ()| ControlFlow::Continue(at));
    match loose {
        ControlFlow::Break(reached) | ControlFlow::Continue(reached) => reached,
    }
}

impl Other {
    pub fn spun(start: u8) -> u8 {
        let spun = iter::repeat(()).try_fold(start, |at, ()| ControlFlow::Continue(at));
        match spun {
            ControlFlow::Break(reached) | ControlFlow::Continue(reached) => reached,
        }
    }
}
