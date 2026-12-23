use grammar::Grammar;
use grammar::notice::TaskNotice;
use grammar::opening::Harnessed;
use invariants::Ignoring;

use super::said::{Block, Hears};
use super::stamp::Stamp;
use crate::step::Trigger;
use crate::{Authorship, Body, Ignored, Line, Skipped, TaskId, Unrecognised};

#[derive(serde::Deserialize, Clone, Copy, Debug)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Source {
    Human,
    TaskNotification,
    Unclassified,
    Coordinator,
    Peer,
    AutoContinuation,
}

#[derive(Debug)]
pub struct Listener {
    stamp: Stamp,
    origin: Option<Block<Source>>,
}

impl Source {
    fn spoke(self, stamp: Stamp, text: Body) -> Line {
        match self {
            Source::Human => stamp.said(Authorship::Owner, text),
            Source::TaskNotification => text
                .said(TaskNotice::read)
                .and_then(|notice| notice.made(|task| TaskId::try_new(task.clone())).ignoring(Ignored::Unstopped))
                .map_or_else(|| Line::Skipped(Skipped::from(stamp)), Line::Ended),
            Source::Unclassified | Source::Coordinator | Source::Peer | Source::AutoContinuation => {
                Line::Skipped(Skipped::from(stamp))
            }
        }
    }
}

impl Source {
    fn trigger(self) -> Trigger {
        match self {
            Source::Human => Trigger::Owner,
            Source::TaskNotification => Trigger::Notification,
            Source::Coordinator | Source::Peer => Trigger::Peer,
            Source::AutoContinuation => Trigger::Continued,
            Source::Unclassified => Trigger::Unclassified,
        }
    }
}

impl Block<Source> {
    pub fn trigger(&self) -> Trigger {
        match self {
            Block::Known(source) => source.trigger(),
            Block::Unknown(_) => Trigger::Unclassified,
        }
    }

    fn spoke(self, stamp: Stamp, text: Body) -> Line {
        match self {
            Block::Known(source) => source.spoke(stamp, text),
            Block::Unknown(unrecognised) => stamp.unrecognised(unrecognised),
        }
    }

    fn silent(self, stamp: Stamp) -> Line {
        match self {
            Block::Known(_) => Line::Skipped(Skipped::from(stamp)),
            Block::Unknown(unrecognised) => stamp.unrecognised(unrecognised),
        }
    }
}

impl Listener {
    pub fn new(stamp: Stamp, origin: Option<Block<Source>>) -> Listener {
        Listener { stamp, origin }
    }
}

impl Hears for Listener {
    fn text(self, text: Body) -> Line {
        match (self.origin, text.said(Harnessed::read)) {
            (Some(origin), _) => origin.spoke(self.stamp, text),
            (None, Some(Harnessed::HookFeedback)) => self.stamp.fed(text),
            (None, Some(Harnessed::PeerMessage | Harnessed::Continuation) | None) => {
                Line::Skipped(Skipped::from(self.stamp))
            }
        }
    }

    fn silence(self) -> Line {
        match self.origin {
            Some(origin) => origin.silent(self.stamp),
            None => Line::Skipped(Skipped::from(self.stamp)),
        }
    }

    fn unrecognised(self, unrecognised: Unrecognised) -> Line {
        self.stamp.unrecognised(unrecognised)
    }
}
