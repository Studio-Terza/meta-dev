pub mod target;

#[derive(store_derive::Statement)]
#[statement("SELECT name FROM people WHERE id = ?1", Row = Named)]
pub struct NamedPerson {
    id: PersonId,
}

#[derive(store_derive::Statement)]
#[statement("SELECT taken, count, value, raw FROM readings", Row = Read)]
pub struct Readings;

#[derive(store_derive::Statement)]
#[statement(
    r#"SELECT count(*) AS counted FROM people"#,
    Row = Counted
)]
pub struct People;
