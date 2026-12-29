pub trait Shape {}

pub struct Shapes {
    held: Vec<Box<dyn Shape>>,
}

pub const NAMED: &str = "dyn Shape";
