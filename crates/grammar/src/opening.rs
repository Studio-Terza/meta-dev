use derive::Foreign;
use logos::Logos;

use crate::{Grammar, Whole};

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
    fn read(text: &str) -> Option<Harnessed> {
        Whole::prefixed::<Lead>(text).map(|prefixed| match prefixed.token {
            Lead::HookFeedback => Harnessed::HookFeedback,
            Lead::PeerMessage => Harnessed::PeerMessage,
            Lead::Continuation => Harnessed::Continuation,
        })
    }
}
