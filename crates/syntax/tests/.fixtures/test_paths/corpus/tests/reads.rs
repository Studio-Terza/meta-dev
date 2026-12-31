use std::fs;
use std::path::{Path, PathBuf};

use test_failure::Golden;

const ROOT: &str = "../..";
const INSIDE: &str = "outer/./inner/../a.txt";
const SIBLING: &str = "inner/../../sibling";
const COMMENT: &str = "// a comment, never a path";

struct Fixture;

impl Fixture {
    const ABOVE: &'static str = "..";
}

#[must_use = "/not/a/path"]
fn texted() -> String {
    String::from("../not/a/path/either")
}

#[test]
fn reads() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let inside = manifest.join(INSIDE);
    let sibling = manifest.join(&SIBLING);
    let root = PathBuf::from(ROOT);
    let absolute = Path::new("/etc/hosts").join("../../../hosts");
    let above = manifest.join(Fixture::ABOVE);
    let read = fs::read_to_string("../notes.txt");
    let golden = Golden::at(manifest, "../shown.txt");
    let kept = [COMMENT, "/// doc", "../not/an/entrypoint"];
    let _ = (inside, sibling, root, absolute, above, read, golden, kept);
}
