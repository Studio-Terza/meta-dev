use std::iter;
use std::ops::ControlFlow;

#[derive(Debug)]
pub enum Walked<F, R> {
    Going(F),
    Reached(R),
}

pub trait Frontier: Sized {
    type Reached;

    fn stepped(self) -> Walked<Self, Self::Reached>;
}

#[derive(Debug)]
pub struct Walk;

impl Walk {
    pub fn walked<F: Frontier>(start: F) -> F::Reached {
        let walked = iter::repeat(()).try_fold(start, |frontier, ()| match frontier.stepped() {
            Walked::Going(next) => ControlFlow::Continue(next),
            Walked::Reached(reached) => ControlFlow::Break(reached),
        });
        match walked {
            ControlFlow::Break(reached) => reached,
            ControlFlow::Continue(_) => unreachable!("an endless repeat stops only by breaking"),
        }
    }
}
