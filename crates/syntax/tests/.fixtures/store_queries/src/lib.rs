#[derive(store_ports::Statement)]
#[statement("SELECT said FROM messages WHERE uuid = ?1", Row = Said)]
pub struct Message {
    pub uuid: Uuid,
}

#[derive(store_ports::Statement)]
#[statement("SELECT count(*) AS counted FROM messages", Row = Counted)]
pub struct Messages;

#[derive(store_ports::Statement)]
pub struct Unlisted;
