use std::string::String as Text;

struct Leaf;

trait Held {
    type Held;

    fn held(&self) -> Self::Held;
}

type Alias = u32;

impl Leaf {
    fn renamed(&self) -> Text {
        Text::new()
    }

    fn qualified(self) -> std::string::String {
        std::string::String::new()
    }

    fn aliased(&self) -> Alias {
        7
    }

    fn bounded<Read: Into<u32>>(&self, read: Read) -> Leaf {
        Leaf
    }

    fn boxed(&self) -> Box<str> {
        "held".into()
    }
}

impl Held for Leaf {
    type Held = u32;

    fn held(&self) -> u32 {
        7
    }
}
