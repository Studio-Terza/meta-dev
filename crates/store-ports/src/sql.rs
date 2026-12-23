use newtype_derive::{Display, Newtype};

#[derive(Newtype, Display, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sql(&'static str);

impl From<Sql> for &str {
    fn from(sql: Sql) -> Self {
        sql.0
    }
}
