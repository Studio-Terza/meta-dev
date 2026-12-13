use crate::claims::{Grain, Item, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Foreign {
    Display,
}

impl Foreign {
    const HOME: &'static str = "std";

    fn path(self) -> &'static [&'static str] {
        match self {
            Foreign::Display => &["fmt", "Display"],
        }
    }

    fn kind(self) -> Kind {
        match self {
            Foreign::Display => Kind::Trait,
        }
    }

    fn item(self) -> Item {
        let path: Vec<String> = self.path().iter().map(|step| (*step).to_owned()).collect();
        Item::of(self.kind(), Foreign::HOME, &path)
    }

    pub(crate) fn resolved(self, item: &Item) -> Option<Foreign> {
        let spelled = self.item().spelled(Grain::Whole);
        (spelled == item.spelled(Grain::Whole)).then_some(self)
    }
}
