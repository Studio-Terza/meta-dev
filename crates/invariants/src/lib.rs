use std::fmt;

pub trait Ignore: Copy + fmt::Display {}

pub trait Ignoring<Value, Failure>: Into<Result<Value, Failure>> {
    fn ignoring(self, _: impl Ignore) -> Option<Value> {
        self.into().into_iter().next()
    }
}

impl<Value, Failure> Ignoring<Value, Failure> for Result<Value, Failure> {}
