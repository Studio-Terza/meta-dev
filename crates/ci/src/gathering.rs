use file_ports::Text;
use machine::{Read, Refusal};

use crate::failure::Failure;
use crate::named::File;

impl File {
    pub(crate) fn reads(files: &[File]) -> Vec<Read> {
        files.iter().map(|file| Read(file.asked())).collect()
    }

    pub(crate) fn texts<Texts: TryFrom<Vec<Text>>>(
        files: impl IntoIterator<Item = File>,
        read: Vec<Result<Text, Refusal>>,
    ) -> Result<Texts, Failure> {
        let texts = files
            .into_iter()
            .zip(read)
            .map(|(path, answered)| answered.map_err(|said| Failure::Unreadable { path, said }));
        let gathered: Vec<Text> = texts.collect::<Result<_, _>>()?;
        Texts::try_from(gathered).map_err(|_unread| Failure::Usage)
    }
}
