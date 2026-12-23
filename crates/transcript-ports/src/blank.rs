use file_ports::Text;
use newtype::Passed;

#[derive(Debug, thiserror::Error)]
#[error("an identifier or timestamp is blank")]
pub struct Blank;

impl Blank {
    pub(crate) fn none(text: &Text) -> Result<Passed, Blank> {
        text.as_ref().chars().next().map(|_first| Passed).ok_or(Blank)
    }
}
