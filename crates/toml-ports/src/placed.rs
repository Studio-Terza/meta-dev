use toml::Spanned;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(transparent)]
pub struct Placed<Read>(Spanned<Read>);

impl<Read> Placed<Read> {
    #[must_use]
    pub fn read(&self) -> &Read {
        self.0.get_ref()
    }

    #[must_use]
    pub fn line(&self, text: &str) -> usize {
        text.get(..self.0.span().start).map_or(0, |before| before.matches('\n').count()) + 1
    }
}
