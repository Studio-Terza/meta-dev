use std::fmt;

pub struct Count(usize);

impl Count {
    pub fn new() -> Self {
        impl Clone for Count {
            fn clone(&self) -> Count {
                Count(self.0)
            }
        }
        Count(0)
    }

    pub fn made() -> Count {
        Count(1)
    }

    pub fn total(&self) -> usize {
        self.0
    }

    pub fn into_total(self) -> usize {
        self.0
    }

    pub fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl fmt::Display for Count {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl fmt::Debug for &Count {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

pub struct Gauge(u8);

impl fmt::Display for Gauge {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}%", self.0)
    }
}

impl fmt::Debug for Gauge {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Gauge({})", self.0)
    }
}

pub mod grouped {
    pub struct Tally(usize);

    impl Tally {
        pub fn made() -> Tally {
            Tally(0)
        }
    }
}

pub struct Tally(u8);

impl Tally {
    pub fn made() -> Tally {
        Tally(1)
    }
}

mod making {
    impl super::Tally {
        fn started() -> super::Tally {
            super::Tally(2)
        }
    }
}

pub mod inner {
    pub struct Held(pub u8);

    impl Held {
        pub fn one(&self) -> u8 {
            self.0
        }
    }
}

use inner::*;

mod early {
    struct Told(u8);

    impl From<Told> for super::Gauge {
        fn from(told: Told) -> super::Gauge {
            super::Gauge(told.0)
        }
    }
}

mod late {
    struct Told(u8);

    impl From<Told> for super::Gauge {
        fn from(told: Told) -> super::Gauge {
            super::Gauge(told.0)
        }
    }
}

pub struct Keeper(u8);

impl Keeper {
    pub fn held() -> Held {
        Held(0)
    }

    pub fn kept() -> inner::Held {
        inner::Held(1)
    }
}
