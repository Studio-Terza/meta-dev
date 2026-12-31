#![no_std]

pub trait Measure {
    fn joined(self, other: Self) -> Self;
}

#[macro_export]
macro_rules! measured {
    ($name:ident) => {
        pub struct $name;

        impl $crate::Measure for $name {
            fn joined(self, _: $name) -> $name {
                self
            }
        }
    };
}

pub struct Homely;

impl Measure for Homely {
    fn joined(self, _: Homely) -> Homely {
        self
    }
}
