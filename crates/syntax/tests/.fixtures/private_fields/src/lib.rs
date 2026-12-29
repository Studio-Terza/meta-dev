pub struct Part;

pub struct Kept {
    part: Part,
}

pub struct Paired(Part, Part);

pub enum Chosen {
    Named { part: Part },
    Bare(Part),
}

pub struct Open {
    pub part: Part,
    pub(crate) near: Part,
    pub(super) above: Part,
    kept: Part,
}

pub struct Bare(pub Part, Part);

struct Hidden(pub(in crate::inner) Part);

pub union Either {
    pub left: u8,
    right: u8,
}

macro_rules! written {
    () => {
        pub struct Written {
            pub part: Part,
        }
    };
}

written!();

mod inner {
    pub struct Deep {
        pub part: super::Part,
    }
}
