pub struct Now; impl port_core::Ask for Now { type Answer = (); }
pub trait Clock {}

pub trait Files {}

#[derive(port_core::Real, Debug)]
pub struct SystemClock(std::time::SystemTime);

#[derive(Debug)]
pub struct Fake;

impl Clock for Fake {}

#[derive(Debug)]
pub struct SystemFiles;

impl port_core::Real for SystemFiles {}

impl Files for SystemFiles {}
