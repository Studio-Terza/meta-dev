use std::str::FromStr;

use grammar::{Unread, Whole};
use json_derive::Foreign;
use logos::Logos;

#[derive(Logos, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harnessed {
    #[regex("Stop hook feedback:(.|\n)*", allow_greedy = true)]
    HookFeedback,
}

impl FromStr for Harnessed {
    type Err = Unread;

    fn from_str(text: &str) -> Result<Harnessed, Unread> {
        Whole::of(text).ok_or(Unread)
    }
}
