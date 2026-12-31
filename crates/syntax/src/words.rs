#[derive(Debug)]
pub(crate) struct Words;

impl Words {
    pub(crate) const TESTING: [&'static str; 5] = ["test", "tests", "testing", "mock", "mocks"];

    pub(crate) fn among(text: &impl ToString, known: &[&str]) -> Option<Words> {
        let letters: Vec<char> = text.to_string().chars().collect();
        let words = letters.chunk_by(|left, right| left.is_alphanumeric() == right.is_alphanumeric());
        words.map(String::from_iter).find(|word| known.contains(&word.as_str())).map(|_| Words)
    }
}
