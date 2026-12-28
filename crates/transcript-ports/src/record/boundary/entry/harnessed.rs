use grammar::{Grammar, Unread, Whole};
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

impl Grammar for Harnessed {
    type Unread = Unread;

    fn parsed(text: &str) -> Result<Harnessed, Unread> {
        Whole::exactly(text).map(|[harnessed]: [Harnessed; 1]| harnessed).ok_or(Unread)
    }
}
