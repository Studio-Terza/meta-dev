fn helper() {
    loop {}
}
#[test]
fn checked() { test_failure::Golden::of(shown).checked(""); }
#[rstest]
fn cased() {}
#[test_case]
fn listed() {}
proptest! {
    #[test]
    fn property(value in 0..1) {}
    #[test]
    fn another(value in 0..1) {}
}
