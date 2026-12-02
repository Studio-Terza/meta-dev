use std::ffi::OsStr;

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

impl AsRef<OsStr> for ProjectSlug {
    fn as_ref(&self) -> &OsStr {
        OsStr::new(&self.0)
    }
}
