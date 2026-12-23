use std::iter;

use invariants::{invariant, invariants};

invariants! {
    enum Invariant {
        Reaching => "a frontier walk ends only by reaching",
    }
}

#[derive(Debug)]
pub enum Walked<F, R> {
    Going(F),
    Reached(R),
}

pub trait Frontier: Sized {
    type Reached;

    fn stepped(self) -> Walked<Self, Self::Reached>;
}

pub trait Stepping: Sized {
    type Item;

    #[must_use]
    fn stepped(self, item: Self::Item) -> Self;
}

#[derive(Debug)]
struct Walking<State, Rest> {
    state: State,
    rest: Rest,
}

impl<State: Stepping, Rest: Iterator<Item = State::Item>> Frontier for Walking<State, Rest> {
    type Reached = State;

    fn stepped(mut self) -> Walked<Self, State> {
        match self.rest.next() {
            Some(item) => Walked::Going(Walking { state: self.state.stepped(item), rest: self.rest }),
            None => Walked::Reached(self.state),
        }
    }
}

#[derive(Debug)]
pub struct Walk;

impl Walk {
    pub fn walked<F: Frontier>(start: F) -> F::Reached {
        let stepping = iter::once(()).cycle().scan(Some(start), |frontier, ()| match frontier.take()?.stepped() {
            Walked::Going(next) => {
                *frontier = Some(next);
                Some(None)
            }
            Walked::Reached(reached) => Some(Some(reached)),
        });
        match stepping.flatten().next() {
            Some(reached) => reached,
            None => invariant!(broken Invariant::Reaching),
        }
    }

    pub fn stepped<State: Stepping, Items: IntoIterator<Item = State::Item>>(start: State, items: Items) -> State {
        Walk::walked(Walking { state: start, rest: items.into_iter() })
    }
}
