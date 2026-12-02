const ROOT: &str = "../..";
const INSIDE: &str = "outer/./inner/../a.txt";
const SIBLING: &str = "inner/../../sibling";

#[test]
fn reads() {
    assert_eq!([ROOT, INSIDE, SIBLING, UP].len(), 4);
}

const UP: &str = "..";
