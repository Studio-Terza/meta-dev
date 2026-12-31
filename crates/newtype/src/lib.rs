pub use pipeline::Count;
pub use variant_ports::Enumerated;

pub trait Newtype: Sized {
    type Inner;

    fn new(inner: Self::Inner) -> Self;
}
