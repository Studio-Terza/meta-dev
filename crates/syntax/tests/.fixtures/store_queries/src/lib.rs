pub(crate) struct People;

impl People {
    const NAMED: &'static str = "SELECT name FROM people";

    pub(crate) fn named() -> Named {
        store_ports::query!(Named, "SELECT name FROM people WHERE id = ?1")
    }

    pub(crate) fn all() -> Named {
        store_ports::query!(Named, People::NAMED)
    }

    pub(crate) fn other() -> Named {
        other_ports::query!(Named, People::NAMED)
    }
}
