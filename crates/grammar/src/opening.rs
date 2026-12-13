use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Lead {
    #[token("Stop hook feedback:")]
    HookFeedback,
    #[token("Another Claude session sent")]
    PeerMessage,
    #[token("This session is being continued")]
    Continuation,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harnessed {
    HookFeedback,
    PeerMessage,
    Continuation,
}

impl Grammar<'_> for Harnessed {
    type Unread = Unread;

    fn parsed(text: &str) -> Result<Harnessed, Unread> {
        let lead = Whole::prefixed::<Lead>(text).ok_or(Unread)?;
        Ok(match lead.token {
            Lead::HookFeedback => Harnessed::HookFeedback,
            Lead::PeerMessage => Harnessed::PeerMessage,
            Lead::Continuation => Harnessed::Continuation,
        })
    }
}
