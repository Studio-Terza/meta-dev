mod ports;
fn suite() {}
mod nested {
    #[test]
    fn compared() { test_failure::cases!("cases.toml"); }
    #[test]
    fn unrecorded() { other::golden!("golden.txt"); }
}
