pub const LIMIT: u8 = 1;

pub enum Choice {
    One,
}

pub fn chosen() -> Choice {
    Choice::One
}

macro_rules! made {
    () => {};
}

made!();

pub mod inner {
    pub struct Inner;
}

pub static COUNT: u8 = 0;

pub type Alias = u8;

pub union Both {
    pub narrow: u8,
    pub wide: u16,
}

pub struct Plainer;

pub trait Shaped {
    const SIDES: u8;

    type Unit;

    fn sides(&self) -> u8;
}
