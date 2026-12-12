#[derive(store_ports::Statement)]
#[statement("SELECT taken FROM readings", Row = Read)]
pub struct Readings;
