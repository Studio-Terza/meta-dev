use crate::Sql;

pub trait Schema: 'static {
    fn sql() -> Sql;
}
