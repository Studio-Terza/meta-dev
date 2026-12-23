use std::convert::Infallible;
use std::fmt::Display;
use std::str::FromStr;

#[derive(
    serde::Deserialize,
    serde::Serialize,
    derive_more::Debug,
    derive_more::Display,
    Clone,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
)]
#[serde(transparent)]
#[debug("{_0:?}")]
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
    pub fn lined(parts: impl IntoIterator<Item: Display>) -> Text {
        let ended: Vec<String> = parts.into_iter().map(|part| format!("{part}\n")).collect();
        Text(ended.concat())
    }

    #[must_use]
    pub fn separating(&self, parts: impl IntoIterator<Item: Display>) -> Text {
        let spelled: Vec<String> = parts.into_iter().map(|part| part.to_string()).collect();
        Text(spelled.join(&self.0))
    }
}

impl AsRef<str> for Text {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl From<Text> for String {
    fn from(text: Text) -> String {
        text.0
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Text {
        Text(text.to_owned())
    }
}

impl FromStr for Text {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Text, Infallible> {
        Ok(Text::from(text))
    }
}
