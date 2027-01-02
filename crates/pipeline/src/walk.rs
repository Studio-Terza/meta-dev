#[derive(Debug)]
pub enum Walked<F, R> {
    Going(F),
    Reached(R),
}

impl<F, R> Walked<F, R> {
    pub fn then<Later>(self, going: impl FnOnce(F) -> Walked<Later, R>) -> Walked<Later, R> {
        match self {
            Walked::Going(next) => going(next),
            Walked::Reached(reached) => Walked::Reached(reached),
        }
    }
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
        let stepping = (0..usize::MAX).scan(Some(start), |frontier, _step| match frontier.take()?.stepped() {
            Walked::Going(next) => {
                *frontier = Some(next);
                Some(None)
            }
            Walked::Reached(reached) => Some(Some(reached)),
        });
        match stepping.flatten().next() {
            Some(reached) => reached,
            None => unreachable!("a frontier walk ends by reaching"),
        }
    }

    pub fn stepped<State: Stepping, Items: IntoIterator<Item = State::Item>>(start: State, items: Items) -> State {
        Walk::walked(Walking { state: start, rest: items.into_iter() })
    }
}
