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
