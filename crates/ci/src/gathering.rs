use file_ports::Text;
use machine::{Read, Refusal};

use crate::failure::Failure;
use crate::named::File;

impl File {
    pub(crate) fn reads(files: &[File]) -> Vec<Read> {
        files.iter().map(|file| Read(file.asked())).collect()
    }

    pub(crate) fn texts(files: Vec<File>, read: Vec<Result<Text, Refusal>>) -> Result<Vec<Text>, Failure> {
        let texts = files
            .into_iter()
            .zip(read)
            .map(|(path, answered)| answered.map_err(|said| Failure::Unreadable { path, said }));
        texts.collect()
    }
}
