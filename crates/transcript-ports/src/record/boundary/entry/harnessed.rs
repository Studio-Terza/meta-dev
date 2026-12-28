use grammar::{Grammar, Unread, Whole};
use json_derive::Foreign;
use logos::Logos;

#[derive(Logos, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harnessed {
    #[token("Stop hook feedback:")]
    HookFeedback,
    #[token("Another Claude session sent")]
    PeerMessage,
    #[token("This session is being continued")]
    Continuation,
}

impl Grammar for Harnessed {
    type Unread = Unread;

    fn parsed(text: &str) -> Result<Harnessed, Unread> {
        Whole::first(text).ok_or(Unread)
    }
}
