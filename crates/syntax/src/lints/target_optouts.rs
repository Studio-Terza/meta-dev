#[derive(Debug)]
pub(crate) struct TargetOptouts;

impl TargetOptouts {
    pub(crate) const HEADLINE: &'static str = "every lib and bin target opts out of test, doctest and bench";
    pub(crate) const FIX: &'static str = "declare the target with test = false, doctest = false and bench = false";
}
