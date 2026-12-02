use std::iter;
use std::ops::ControlFlow;

pub struct Walk;

pub struct Poll;

impl Walk {
    pub fn walked(start: u8) -> u8 {
        let walked = iter::repeat(()).try_fold(start, |at, ()| ControlFlow::Break(at));
        match walked {
            ControlFlow::Break(reached) | ControlFlow::Continue(reached) => reached,
        }
    }
}

impl Poll {
    pub fn polled() -> Option<u8> {
        iter::repeat_with(|| 1).find(|tick| *tick > 0)
    }

    pub fn counted() -> Option<u8> {
        let mut left = 3;
        iter::from_fn(move || left.checked_sub(1)).last()
    }

    pub fn summed(start: u8) -> u8 {
        (iter::repeat(1).take(3)).fold(start, |sum, one| sum + one)
    }

    pub fn padded(widths: &[u8]) -> Vec<u8> {
        widths.iter().copied().chain(iter::repeat(0)).take(4).collect()
    }

    pub fn spun(start: u8) -> u8 {
        (iter::repeat(())).map(|()| start).fold(start, |held, _| held)
    }
}
