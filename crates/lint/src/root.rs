use std::path::PathBuf;

use newtype::Newtype;

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Root(PathBuf);
