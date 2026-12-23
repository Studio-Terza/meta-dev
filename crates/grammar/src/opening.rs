use file_ports::Text;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unread, Whole};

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

    fn parsed(text: &Text) -> Result<Harnessed, Unread> {
        Whole::prefixed(text).map(|prefixed| prefixed.token).ok_or(Unread)
    }
}
