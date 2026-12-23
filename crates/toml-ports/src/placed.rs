use file_ports::{Joint, Text};
use number_ports::{Count, Ordinal};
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
    pub fn line(&self, text: &Text) -> Ordinal {
        let before = text.as_ref().get(..self.0.span().start).unwrap_or_default();
        Ordinal::past(Count::of(Joint::Rows.within(&Text::from(before))))
    }
}
