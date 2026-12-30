use std::str::FromStr;

use grammar::{Unread, Whole};
use json_derive::Foreign;
use logos::Logos;

#[derive(Logos, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harnessed {
    #[regex("Stop hook feedback:(.|\n)*", allow_greedy = true)]
    HookFeedback,
    #[regex("Another Claude session sent(.|\n)*", allow_greedy = true)]
    PeerMessage,
    #[regex("This session is being continued(.|\n)*", allow_greedy = true)]
    Continuation,
}

impl FromStr for Harnessed {
    type Err = Unread;

    fn from_str(text: &str) -> Result<Harnessed, Unread> {
        Whole::lexed(text).and_then(Whole::only).ok_or(Unread)
    }
}
