pub trait Tagged {
    type Origin;
}

pub trait Marked {}

pub trait Carrying {
    const DATA: &'static str;
}

pub trait Acting {
    type Output;

    fn acted(&self) -> Self::Output;
}

pub trait Joining {
    fn joined(self, other: Self) -> Self;
}

pub enum Ours {}

impl Tagged for String {
    type Origin = Ours;
}
