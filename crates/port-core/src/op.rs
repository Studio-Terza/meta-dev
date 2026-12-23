pub trait Ask {
    type Answer;
}

pub trait Serve<A: Ask> {
    fn ask(&self, asked: A) -> A::Answer;
}
