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

#[derive(Clone, Copy, Debug)]
pub enum Joint {
    Run,
    Words,
    Listed,
    Path,
    Rows,
    Lines,
}

impl Joint {
    #[must_use]
    pub fn joining(self, parts: impl IntoIterator<Item: Display>) -> Text {
        let told: Vec<String> = parts.into_iter().map(|part| part.to_string()).collect();
        Text(match self {
            Joint::Run => told.concat(),
            Joint::Words => told.join(" "),
            Joint::Listed => told.join(", "),
            Joint::Path => told.join("::"),
            Joint::Rows => told.join("\n"),
            Joint::Lines => told.iter().map(|line| format!("{line}\n")).collect::<Vec<String>>().concat(),
        })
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
    pub fn segments(&self) -> Vec<Text> {
        let letters: Vec<char> = self.0.chars().collect();
        let runs = letters.chunk_by(|one, two| (*one == ':') == (*two == ':'));
        runs.filter(|run| run.first() != Some(&':')).map(|run| Text(run.iter().collect())).collect()
    }

    #[must_use]
    pub fn identifier(&self) -> Text {
        Text(self.0.chars().map(|letter| if letter == '-' { '_' } else { letter }).collect())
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
