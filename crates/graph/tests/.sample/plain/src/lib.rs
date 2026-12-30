#![no_std]

extern crate alloc;

use alloc::string::String;
use core::str::FromStr;

pub struct Named;
pub struct Unnamed;

impl Named {
    pub fn outside(_: &str) -> Named {
        loop {}
    }
    pub fn same(_: Named) -> Named {
        loop {}
    }
}

impl FromStr for Named {
    type Err = Unnamed;
    fn from_str(_: &str) -> Result<Named, Unnamed> {
        loop {}
    }
}

impl PartialEq for Named {
    fn eq(&self, _: &Named) -> bool {
        loop {}
    }
}

impl From<String> for Named {
    fn from(_: String) -> Named {
        loop {}
    }
}
