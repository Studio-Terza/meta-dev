use file_ports::{Location, Text};
use newtype_derive::Display;

#[derive(Display, Clone, Debug, PartialEq, Eq)]
pub struct ProjectSlug(Text);

impl From<&Location> for ProjectSlug {
    fn from(workspace: &Location) -> ProjectSlug {
        let spelled = workspace.to_string();
        let slugged = spelled.chars().map(|letter| if letter.is_ascii_alphanumeric() { letter } else { '-' });
        ProjectSlug(Text::new(slugged.collect()))
    }
}
