pub struct Polling;

pub struct Waiting;

impl Polling {
    pub fn polled(&self, left: u8) -> u8 {
        Waiting::waited(&Waiting, left)
    }
}

impl Waiting {
    pub fn waited(&self, left: u8) -> u8 {
        Polling::polled(&Polling, left.saturating_sub(1))
    }

    pub fn quiet(&self) -> u8 {
        Polling.polled(1)
    }
}

pub struct Countdown;

pub trait Counted {
    fn counted(self, left: u8) -> u8;
}

impl Counted for &Countdown {
    fn counted(self, left: u8) -> u8 {
        match left {
            0 => 0,
            _ => Self::counted(self, left - 1) + 1,
        }
    }
}

pub fn again(left: u8) -> u8 {
    again(left.saturating_sub(1))
}
