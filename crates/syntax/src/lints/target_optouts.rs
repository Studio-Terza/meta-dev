#[derive(Debug)]
pub(crate) struct TargetOptouts;

impl TargetOptouts {
    pub(crate) const FIX: &'static str = "declare the target with test = false, doctest = false and bench = false";
}
