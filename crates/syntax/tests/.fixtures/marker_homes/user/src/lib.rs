use home::{Acting, Carrying, Marked, Ours, Tagged};

#[derive(home::Tagged)]
pub struct Derived;

pub struct Hand;

impl Tagged for Hand {
    type Origin = Ours;
}

impl Marked for Hand {}

impl Carrying for Hand {
    const DATA: &'static str = "hand";
}

impl Acting for Hand {
    type Output = Hand;

    fn acted(&self) -> Hand {
        Hand
    }
}
