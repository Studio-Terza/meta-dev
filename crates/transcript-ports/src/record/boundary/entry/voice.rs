use super::harnessed::Harnessed;
use super::stamp::Stamp;
use crate::step::Trigger;
use crate::{Authorship, Body, Line};

#[derive(serde::Deserialize, Clone, Copy, Debug)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Source {
    Human,
    TaskNotification,
    Coordinator,
    Peer,
    AutoContinuation,
    #[serde(other)]
    Unclassified,
}

impl Source {
    pub fn heard(origin: Option<Source>, stamp: Stamp, text: Body) -> Option<Line> {
        match (origin, text.read::<Harnessed>()) {
            (Some(Source::Human), _) => stamp.said(Authorship::Owner, text),
            (None, Some(Harnessed::HookFeedback)) => stamp.fed(text),
            (None, Some(Harnessed::PeerMessage | Harnessed::Continuation) | None)
            | (
                Some(
                    Source::TaskNotification
                    | Source::Coordinator
                    | Source::Peer
                    | Source::AutoContinuation
                    | Source::Unclassified,
                ),
                _,
            ) => None,
        }
    }

    pub fn trigger(self) -> Trigger {
        match self {
            Source::Human => Trigger::Owner,
            Source::TaskNotification => Trigger::Notification,
            Source::Coordinator | Source::Peer => Trigger::Peer,
            Source::AutoContinuation => Trigger::Continued,
            Source::Unclassified => Trigger::Unclassified,
        }
    }
}
