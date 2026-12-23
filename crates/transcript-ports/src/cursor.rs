use file_ports::Size;
use newtype::Wrapping;
use newtype_derive::{Display, Measure, Newtype};
use number_ports::Count;

#[derive(Newtype, Display, Measure, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cursor(Count);

impl From<Cursor> for Size {
    fn from(cursor: Cursor) -> Size {
        match u64::try_from(cursor.0.taken()) {
            Ok(read) => Size::new(read),
            Err(_beyond) => Size::new(u64::MAX),
        }
    }
}
