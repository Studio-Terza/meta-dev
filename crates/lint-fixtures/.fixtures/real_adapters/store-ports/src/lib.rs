#[derive(port_core::Ask)]
pub struct Lock;

#[derive(port_core::Real, Debug)]
pub struct FileStore<C>(std::fs::File, C);
