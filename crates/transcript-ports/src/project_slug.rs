use std::path::Path;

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

impl AsRef<Path> for ProjectSlug {
    fn as_ref(&self) -> &Path {
        Path::new(&self.0)
    }
}
