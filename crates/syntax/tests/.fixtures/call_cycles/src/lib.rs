mod loops;

pub enum Tree {
    Leaf(u8),
    Node(Vec<Tree>),
}

pub struct Width(u8);

impl Tree {
    pub fn total(&self) -> u8 {
        match self {
            Tree::Leaf(value) => *value,
            Tree::Node(children) => children.iter().map(Tree::total).sum::<u8>().max(self.depth()),
        }
    }

    fn depth(&self) -> u8 {
        match self {
            Tree::Leaf(value) => Width::from(*value).0,
            Tree::Node(children) => children.first().map_or(0, |child| Self::total(child)),
        }
    }
}

impl From<u8> for Width {
    fn from(value: u8) -> Width {
        Width(value)
    }
}

impl From<u16> for Width {
    fn from(value: u16) -> Width {
        Width::from(value.to_le_bytes()[0])
    }
}

struct Gauge;

struct Scale;

impl Scale {
    fn scaled(value: u8) -> u8 {
        Gauge::read(value)
    }
}

impl Gauge {
    fn read(value: u8) -> u8 {
        value
    }
}

trait Measured {
    fn measured(&self) -> u8 {
        Scale::scaled(1)
    }
}
