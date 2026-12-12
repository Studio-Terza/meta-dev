#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said(String);

impl Said {
    pub(crate) fn new(text: String) -> Said {
        Said(text)
    }
}

impl AsRef<str> for Said {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
