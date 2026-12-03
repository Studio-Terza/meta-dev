pub mod target;

pub struct People;

impl People {
    pub fn named() -> Named {
        store_ports::query!(Named, "SELECT name FROM people WHERE id = ?1")
    }

    pub fn read() -> Read {
        store_ports::query!(Read, "SELECT taken, count, value, raw FROM readings")
    }

    pub fn counted() -> Counted {
        store_ports::query!(Counted, "SELECT count(*) AS counted FROM people")
    }
}
