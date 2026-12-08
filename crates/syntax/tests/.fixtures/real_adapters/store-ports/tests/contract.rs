use clock_ports::SystemClock; use store_ports::FileStore; impl port_core::Serve<clock_ports::Now> for Stepped {} impl port_core::Serve<store_ports::Lock> for Stepped {}
