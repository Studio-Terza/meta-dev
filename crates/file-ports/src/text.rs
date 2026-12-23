use std::convert::Infallible;
use std::fmt::Display;
use std::str::FromStr;

#[derive(
    serde::Deserialize,
    serde::Serialize,
    derive_more::Display,
    Clone,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
)]
pub struct Text(String);

impl Text {
    #[must_use]
    pub fn new(text: String) -> Text {
        Text(text)
    }

    #[must_use]
    pub fn told(said: &(impl Display + ?Sized)) -> Text {
        Text(said.to_string())
    }

    #[must_use]
    pub fn read(&self) -> &str {
        &self.0
    }
}

impl From<Text> for String {
    fn from(text: Text) -> String {
        text.0
    }
}

impl FromStr for Text {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Text, Infallible> {
        Ok(Text(text.to_owned()))
    }
}
