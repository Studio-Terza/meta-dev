pub mod inner;
pub mod target;

pub struct Walked;

#[derive(store_ports::Statement)]
#[statement("SELECT name FROM people WHERE id = ?1", Row = Named)]
pub struct NamedPerson;

#[derive(store_ports::Statement)]
#[statement("SELECT count(*) AS counted FROM people", Row = Counted)]
pub struct People;
