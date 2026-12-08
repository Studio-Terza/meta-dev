use clock_ports::{Fake, Files as Disk, Now, SystemClock};
impl port_core::Serve<Now> for S {} impl port_core::Serve<store_ports::Lock> for S {} impl Disk for S {} impl clock_ports::Clock for S {} impl std::fmt::Debug for S {} impl app::Shown for S {}
const RAN: &str = env!("CARGO_BIN_EXE_design");
