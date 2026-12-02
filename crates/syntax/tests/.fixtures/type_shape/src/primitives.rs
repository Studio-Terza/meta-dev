pub struct Raw(u32);
#[derive(Newtype)]
pub struct Counted(u32);
#[derive(Newtype)]
pub struct Flagged(bool);
pub struct Holder<Viewed: AsRef<str>>(Viewed);
pub struct Converted;
impl From<u64> for Converted { fn from(_: u64) -> Converted { Converted } }
pub trait Measured { type Unit; }
impl Measured for Converted { type Unit = i64; }
impl Converted { pub fn counted(&self, at: usize) -> Counted { Counted(0) } }
