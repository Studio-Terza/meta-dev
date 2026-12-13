fn main() {
    println!("cargo::rerun-if-changed=src/schema.sql");
    println!("cargo::rerun-if-changed=tests");
}
