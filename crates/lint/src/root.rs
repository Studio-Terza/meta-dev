use file_ports::Location;
use newtype_derive::Newtype;

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Root(Location);

impl Root {
    pub fn at<Held>(&self, built: impl FnOnce(&Location) -> Held) -> Held {
        built(&self.0)
    }

    #[must_use]
    pub fn joined(&self, below: &Root) -> Root {
        Root(self.0.join(below.0.as_os_str()).normalized())
    }
}
