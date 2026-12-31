use super::harnessed::Harnessed;
use super::stamp::Stamp;
use crate::{Authorship, Body, Line};

#[derive(serde::Deserialize, Clone, Copy, Debug)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Source {
    Human,
    #[serde(other)]
    Other,
}

impl Source {
    pub fn heard(origin: Option<Source>, stamp: Stamp, text: Body) -> Option<Line> {
        match (origin, text.read::<Harnessed>()) {
            (Some(Source::Human), _) => stamp.said(Authorship::Owner, text),
            (None, Some(Harnessed::HookFeedback)) => stamp.fed(text),
            (None, None) | (Some(Source::Other), _) => None,
        }
    }
}
