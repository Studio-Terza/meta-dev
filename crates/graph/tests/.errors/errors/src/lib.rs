#![no_std]

use core::error::Error;
use core::fmt;

pub struct Answer;

#[derive(Debug)]
pub struct Refusal;

#[derive(Debug)]
pub struct Failure;

impl fmt::Display for Refusal {
    fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        loop {}
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        loop {}
    }
}

impl Error for Refusal {}
impl Error for Failure {}

impl From<Refusal> for Failure {
    fn from(_: Refusal) -> Failure {
        loop {}
    }
}

impl From<Failure> for Answer {
    fn from(_: Failure) -> Answer {
        loop {}
    }
}

impl Answer {
    pub fn asked() -> Result<Answer, Refusal> {
        loop {}
    }
    pub fn worded(_: Refusal) -> Failure {
        loop {}
    }
    pub fn dropped(_: &Refusal) {
        loop {}
    }
    pub fn replaced(_: Result<Answer, Refusal>) -> Option<Answer> {
        loop {}
    }
    pub fn carried(_: Refusal) -> Result<Answer, Failure> {
        loop {}
    }
}
