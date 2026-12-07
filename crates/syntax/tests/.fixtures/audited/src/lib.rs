#[derive(Debug)]
struct Kept;

trait Shared {
    fn kept(&self) -> Kept;
}
