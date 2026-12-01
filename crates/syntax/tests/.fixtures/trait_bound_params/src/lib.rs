pub trait Shape {
    fn area(&self) -> u32;

    fn sides(&self) -> u32;
}

pub struct Square(u32);

pub struct Report;

impl Shape for Square {
    fn area(&self) -> u32 {
        self.0 * self.0
    }

    fn sides(&self) -> u32 {
        4
    }
}

impl Square {
    pub fn side(&self) -> u32 {
        self.0
    }
}

impl Report {
    pub fn traited(square: &Square) -> u32 {
        square.area() + square.sides()
    }

    pub fn inherent(square: &Square) -> u32 {
        square.area() + square.side()
    }

    pub fn fielded(square: &Square) -> u32 {
        square.area() + square.0
    }

    pub fn passed(square: &Square) -> u32 {
        square.area() + Report::traited(square)
    }

    pub fn generic(shape: &impl Shape) -> u32 {
        shape.area()
    }
}
