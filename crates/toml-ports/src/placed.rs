use file_ports::Text;
use number_ports::{Count, Ordinal};
use pipeline::Measure;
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
    pub fn line(&self, text: &Text) -> Count {
        let before = text.as_ref().get(..self.0.span().start).unwrap_or_default();
        Count::of(before.matches('\n')).joined(Count::from(Ordinal::default()))
    }
}
