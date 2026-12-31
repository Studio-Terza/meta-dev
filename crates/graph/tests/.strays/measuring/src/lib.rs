#![no_std]

measured::measured!(Generated);

pub struct Hand;

impl measured::Measure for Hand {
    fn joined(self, _: Hand) -> Hand {
        self
    }
}

impl measured::Measure for &'static Hand {
    fn joined(self, _: &'static Hand) -> &'static Hand {
        self
    }
}

impl Clone for Hand {
    fn clone(&self) -> Hand {
        Hand
    }
}
