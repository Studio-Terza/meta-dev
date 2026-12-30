use std::fmt;

use file_ports::Location;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectSlug(String);

impl ProjectSlug {
    const JOINER: char = '-';
}

impl From<&Location> for ProjectSlug {
    fn from(workspace: &Location) -> ProjectSlug {
        let slugged = workspace
            .display()
            .to_string()
            .chars()
            .map(|letter| if letter.is_ascii_alphanumeric() { letter } else { ProjectSlug::JOINER })
            .collect();
        ProjectSlug(slugged)
    }
}

impl fmt::Display for ProjectSlug {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
