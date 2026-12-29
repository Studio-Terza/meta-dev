pub trait Shape {}

pub struct Held(Vec<Box<dyn Shape>>);
