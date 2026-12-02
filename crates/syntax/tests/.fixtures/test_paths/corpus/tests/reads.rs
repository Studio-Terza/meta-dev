const ROOT: &str = "../..";
const INSIDE: &str = "outer/./inner/../a.txt";
const SIBLING: &str = "inner/../../sibling";
const ABSOLUTE: &str = "/etc/hosts";

#[test]
fn reads() {
    assert_eq!([ROOT, INSIDE, SIBLING, ABSOLUTE, UP].len(), 5);
}

const UP: &str = "..";
