use std::fmt;

use file_ports::Text;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Cause(Text);

impl Cause {
    #[must_use]
    pub fn told(failure: &impl fmt::Display) -> Cause {
        Cause(Text::told(failure))
    }
}
