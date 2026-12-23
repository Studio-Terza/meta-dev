pub trait Shape {
    fn area(&self) -> Area;

    fn sides(&self) -> Area;
}

pub trait Drawn {
    fn drawn(&self) -> Area;
}

pub trait Weighed {
    type Load;

    fn declared(&self, square: &Square) -> Area;

    fn loaded(&self, load: &Self::Load) -> Area;
}

pub struct Area(u32);

pub struct Square(Area);

pub struct Boxed(Area);

pub struct Both(Area);

pub struct Made(Area);

pub struct Spelled(Area);

pub struct Measured(Area);

pub struct Report;

impl AsRef<str> for Spelled {
    fn as_ref(&self) -> &str {
        ""
    }
}

impl AsRef<Area> for Measured {
    fn as_ref(&self) -> &Area {
        &self.0
    }
}

impl Shape for Square {
    fn area(&self) -> Area {
        Area(0)
    }

    fn sides(&self) -> Area {
        Area(4)
    }
}

impl Shape for Boxed {
    fn area(&self) -> Area {
        Area(0)
    }

    fn sides(&self) -> Area {
        Area(4)
    }
}

impl Boxed {
    pub fn side(&self) -> Area {
        Area(0)
    }
}

impl Shape for Both {
    fn area(&self) -> Area {
        Area(0)
    }

    fn sides(&self) -> Area {
        Area(4)
    }
}

impl Drawn for Both {
    fn drawn(&self) -> Area {
        Area(0)
    }
}

impl From<Area> for Made {
    fn from(area: Area) -> Made {
        Made(area)
    }
}

impl Report {
    pub fn traited(square: &Square) -> Area {
        square.area()
    }

    pub fn owned(square: Square) -> Area {
        square.sides()
    }

    pub fn inherent(boxed: &Boxed) -> Area {
        boxed.side()
    }

    pub fn two(both: &Both) -> Area {
        both.drawn()
    }

    pub fn spelled(spelled: &Spelled) -> Area {
        Area(0)
    }

    pub fn measured(measured: &Measured) -> Area {
        Area(0)
    }

    pub fn made(made: &Made) -> Area {
        Area(0)
    }

    pub fn generic(shape: &impl Shape) -> Area {
        shape.area()
    }

    fn hidden(square: &Square) -> Area {
        square.area()
    }
}

impl Weighed for Report {
    type Load = Square;

    fn declared(&self, square: &Square) -> Area {
        square.area()
    }

    fn loaded(&self, load: &Square) -> Area {
        load.area()
    }
}

impl Shape for Report {
    fn area(&self) -> Area {
        Area(0)
    }

    fn sides(&self) -> Area {
        Area(0)
    }
}
