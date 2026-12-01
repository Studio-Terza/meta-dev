pub trait Tagged {
    type Origin;
}

pub trait Acting {
    type Output;

    fn acted(&self) -> Self::Output;
}

pub enum Ours {}

impl Tagged for String {
    type Origin = Ours;
}
