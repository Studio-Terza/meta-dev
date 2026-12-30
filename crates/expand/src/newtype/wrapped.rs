mod expansion;
mod only_field;

use syn::{Member, Type};

pub use expansion::{Constructors, Deserializing, Formatting, Serializing, Storing, Strategy};

#[derive(Debug)]
struct OnlyField {
    member: Member,
    inner: Type,
}
