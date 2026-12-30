use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

#[derive(json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
pub struct ProjectSlug(String);

impl ProjectSlug {
    const JOINER: char = '-';
}

impl FromStr for ProjectSlug {
    type Err = Infallible;

    fn from_str(workspace: &str) -> Result<ProjectSlug, Infallible> {
        let slugged = workspace
            .chars()
            .map(|letter| if letter.is_ascii_alphanumeric() { letter } else { ProjectSlug::JOINER })
            .collect();
        Ok(ProjectSlug(slugged))
    }
}

impl fmt::Display for ProjectSlug {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
