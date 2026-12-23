pub trait Shape {}

pub struct Held(pub Vec<Box<dyn Shape>>);
