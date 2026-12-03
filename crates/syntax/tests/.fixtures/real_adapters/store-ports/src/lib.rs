#[port_core::port]
pub trait Store {}

#[derive(port_core::Real, Debug)]
pub struct FileStore<C>(std::fs::File, C);
