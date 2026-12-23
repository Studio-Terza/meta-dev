use std::borrow::Borrow;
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

#[derive(derive_more::Display, Clone, Copy, Debug)]
pub enum Joint {
    #[display("")]
    Run,
    #[display(" ")]
    Words,
    #[display(", ")]
    Listed,
    #[display("::")]
    Path,
    #[display("\n")]
    Rows,
    #[display("\n")]
    Lines,
}

impl Joint {
    #[must_use]
    pub fn joining(self, parts: impl IntoIterator<Item: Display>) -> Text {
        let ending = match self {
            Joint::Lines => Some(Text::default()),
            Joint::Run | Joint::Words | Joint::Listed | Joint::Path | Joint::Rows => None,
        };
        let told: Vec<Text> = parts.into_iter().map(|part| Text::told(&part)).chain(ending).collect();
        Text(told.join(self.to_string().as_str()))
    }

    #[must_use]
    pub fn within(self, whole: &Text) -> Vec<Text> {
        whole.0.matches(self.to_string().as_str()).map(Text::from).collect()
    }
}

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
    pub fn segments(path: &Text) -> Vec<Text> {
        let letters: Vec<char> = path.0.chars().collect();
        let runs = letters.chunk_by(|one, two| (*one == ':') == (*two == ':'));
        runs.filter(|run| run.first() != Some(&':')).map(|run| Text(run.iter().collect())).collect()
    }

    #[must_use]
    pub fn identifier(name: &Text) -> Text {
        Text(name.0.chars().map(|letter| if letter == '-' { '_' } else { letter }).collect())
    }
}

impl Borrow<str> for Text {
    fn borrow(&self) -> &str {
        &self.0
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
