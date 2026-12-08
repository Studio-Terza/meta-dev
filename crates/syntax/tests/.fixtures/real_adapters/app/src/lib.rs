use clock_ports::{Fake, SystemClock as Clock};

const WIRED: clock_ports::SystemClock = clock_ports::SystemClock;

const READ: clock_ports::SystemFiles = clock_ports::SystemFiles;
const RAN: &str = env!("CARGO_BIN_EXE_app");
