use std::fs::{self, File};
use std::os::unix::fs::MetadataExt;
use std::thread;
const SCRATCH: tempfile::TempDir = tempfile::tempdir();
const READ: () = assert!(std::fs::exists("p"));
