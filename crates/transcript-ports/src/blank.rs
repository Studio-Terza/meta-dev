use file_ports::Text;

#[derive(Debug, thiserror::Error)]
#[error("an identifier or timestamp is blank")]
pub struct Blank;

impl Blank {
    pub(crate) fn unless<Made>(text: Text, made: impl FnOnce(Text) -> Made) -> Result<Made, Blank> {
        if text == Text::default() { Err(Blank) } else { Ok(made(text)) }
    }
}
