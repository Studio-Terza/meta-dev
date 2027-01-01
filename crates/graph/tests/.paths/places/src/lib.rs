#![no_std]

extern crate alloc;

use alloc::vec::Vec;

use file_ports::Location;

pub struct Places;
pub struct Read;
pub struct Listing;

pub trait Request {
    type Answer;
    fn answer(&self) -> Self::Answer;
}

impl Places {
    pub fn memory(&self) -> Location {
        loop {}
    }
    pub fn tree(&self) -> Read {
        loop {}
    }
    pub fn resolved(&self, _: Location) -> Read {
        loop {}
    }
}

impl Request for Listing {
    type Answer = Result<Vec<Location>, Read>;
    fn answer(&self) -> Self::Answer {
        loop {}
    }
}
