use file_ports::Text;
use json_ports::Switch;

#[derive(Debug, serde::Deserialize)]
pub struct Column {
    name: Text,
    type_info: Storage,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(from = "Option<Switch>")]
pub enum Nullable {
    Never,
    Possible,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub enum Storage {
    Integer,
    Int4,
    Int64,
    Real,
    Float,
    Text,
    Blob,
    #[serde(other)]
    Unmapped,
}

#[derive(Debug)]
pub struct Described {
    column: Column,
    nullable: Nullable,
}

impl Column {
    pub(super) fn described(self, nullable: Nullable) -> Described {
        Described { column: self, nullable }
    }
}

impl Described {
    #[must_use]
    pub fn storage(&self) -> Storage {
        self.column.type_info
    }

    pub fn made<Held>(&self, built: impl FnOnce(Nullable) -> Held) -> Held {
        built(self.nullable)
    }
}

impl AsRef<Text> for Described {
    fn as_ref(&self) -> &Text {
        &self.column.name
    }
}

impl Nullable {
    #[must_use]
    pub fn possible(self) -> Option<Nullable> {
        match self {
            Nullable::Never => None,
            Nullable::Possible => Some(self),
        }
    }
}

impl Storage {
    #[must_use]
    pub fn spelled(self) -> Option<&'static str> {
        match self {
            Storage::Integer | Storage::Int4 | Storage::Int64 => Some("i64"),
            Storage::Real | Storage::Float => Some("f64"),
            Storage::Text => Some("::std::string::String"),
            Storage::Blob => Some("::std::vec::Vec<u8>"),
            Storage::Unmapped => None,
        }
    }
}

impl From<Option<Switch>> for Nullable {
    fn from(described: Option<Switch>) -> Nullable {
        match described {
            Some(Switch::Off) => Nullable::Never,
            Some(Switch::On) | None => Nullable::Possible,
        }
    }
}
