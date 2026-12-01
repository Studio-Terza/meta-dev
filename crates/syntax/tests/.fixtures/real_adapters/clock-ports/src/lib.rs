#[port_core::port]
pub trait Clock {}

pub trait Files {}

#[derive(port_core::Real, Debug)]
pub struct SystemClock;

#[derive(Debug)]
pub struct Fake;

impl Clock for Fake {}
