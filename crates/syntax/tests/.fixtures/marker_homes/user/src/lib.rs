use home::{Acting, Ours, Tagged};

#[derive(home::Tagged)]
pub struct Derived;

pub struct Hand;

impl Tagged for Hand {
    type Origin = Ours;
}

impl Acting for Hand {
    type Output = Hand;

    fn acted(&self) -> Hand {
        Hand
    }
}
