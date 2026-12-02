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
    pub fn titled(&self) -> u32 {
        impl Clone for Report {
            fn clone(&self) -> Report {
                Report
            }
        }
        0
    }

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

    pub fn wrapped(square: &Square) -> u32 {
        (square).area()
    }

    pub fn borrowed(square: &Square) -> u32 {
        (&square).sides()
    }

    pub fn logged(square: &Square) -> u32 {
        println!("{}", square.side());
        square.area()
    }

    pub fn checked(square: &Square) -> u32 {
        debug_assert!(true);
        square.area()
    }
}
