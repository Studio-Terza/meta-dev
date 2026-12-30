mod count;
mod ignored;

pub use count::Count;
pub use ignored::Ignored;
pub use invariants::Ignoring;
pub use variant_ports::Enumerated;

pub trait Newtype: Sized {
    type Inner;

    fn new(inner: Self::Inner) -> Self;
}
