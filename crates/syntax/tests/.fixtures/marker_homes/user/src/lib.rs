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

mod renamed {
    use home::Joining as Joins;

    #[derive(home::Joining)]
    pub struct Written;

    pub struct Hand;

    impl Joins for Hand {
        fn joined(self, _: Hand) -> Hand {
            self
        }
    }
}

mod local {
    pub trait Joining {
        fn joined(self);
    }

    pub struct Hand;

    impl Joining for Hand {
        fn joined(self) {}
    }
}
