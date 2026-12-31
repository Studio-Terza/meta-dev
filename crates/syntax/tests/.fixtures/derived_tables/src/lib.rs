pub enum Kind {
    Lib,
    Bin,
    Test,
}

pub enum Other {
    One,
}

pub struct Section {
    key: &'static str,
    kind: Kind,
}

pub const ALL: [Kind; 3] = [Kind::Lib, Kind::Bin, Kind::Test];
pub const SPELLED: [(&str, Kind); 2] = [("lib", Kind::Lib), ("bin", Kind::Bin)];
pub const SECTIONS: [Section; 2] = [Section { key: "lib", kind: Kind::Lib }, Section { key: "bin", kind: Kind::Bin }];
pub const MIXED: [(&str, Kind, Other); 1] = [("lib", Kind::Lib, Other::One)];
pub const TWICE: [Kind; 2] = [Kind::Lib, Kind::Lib];
pub const ONE: [(&str, Kind); 1] = [("one", Kind::Lib)];
pub const ACROSS: [(&str, Kind); 2] = [("lib", Kind::Lib), ("one", Other::One)];
pub const VALUES: [(&str, u8); 2] = [("low", limits::low), ("high", limits::high)];
pub const IMPORTED: [(&str, Kind); 2] = [("lib", Lib), ("bin", Bin)];
pub const CALLED: [(&str, Kind, u8); 2] = [("lib", Kind::Lib, limits::low()), ("bin", Kind::Bin, limits::high())];

impl Kind {
    pub fn word(&self) -> &'static str {
        match self {
            Kind::Lib | Kind::Bin => "built",
            Kind::Test => "tested",
        }
    }

    pub fn built(&self) -> Option<()> {
        match self {
            Kind::Lib | Kind::Bin => Some(()),
            Kind::Test => None,
        }
    }

    pub fn either(&self) -> Option<u8> {
        match self {
            Kind::Lib | Kind::Bin => true,
            Kind::Test => false,
        }
        .then_some(1)
    }

    pub fn guarded(&self, given: u8) -> u8 {
        match self {
            Kind::Lib if given > 0 => 1,
            Kind::Lib | Kind::Bin => 2,
            Kind::Test => 3,
        }
    }

    pub fn computed(&self, given: u8) -> u8 {
        match self {
            Kind::Lib => given,
            Kind::Bin | Kind::Test => 0,
        }
    }
}

impl Other {
    const BUILT: [Kind; 2] = [Kind::Lib, Kind::Bin];
}
