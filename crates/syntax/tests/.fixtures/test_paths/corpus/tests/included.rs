mod inline {
    #[path = "../../../other/src/lib.rs"]
    mod beside;
}

#[path = "../src/lib.rs"]
mod own;

#[path = "../../other/src/lib.rs"]
mod other;

mod deep;
