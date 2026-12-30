use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectSlug(String);

impl ProjectSlug {
    const JOINER: char = '-';

    #[must_use]
    pub fn of(workspace: &str) -> ProjectSlug {
        let slugged = workspace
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
