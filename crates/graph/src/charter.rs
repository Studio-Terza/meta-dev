use std::collections::BTreeMap;

use file_ports::{Disk, FileFailure, Files, Location};
use json_ports::{Json, JsonFailure};
use rustdoc_types::Crate;
use toml_ports::{Toml, TomlFailure};

use crate::{Charter, Documented};

#[derive(Debug, thiserror::Error)]
pub enum Undocumented {
    #[error(transparent)]
    Unread(#[from] FileFailure),
    #[error(transparent)]
    Unparsed(#[from] JsonFailure),
    #[error("a crate's manifest does not read: {0}")]
    Unchartered(#[from] TomlFailure),
    #[error("{} names no file its crate starts from", .0.display())]
    Rootless(Location),
}

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Manifest {
    package: Packaged,
}

#[derive(Debug, serde::Deserialize)]
struct Packaged {
    #[serde(default)]
    metadata: Metadata,
}

#[derive(Debug, Default, serde::Deserialize)]
struct Metadata {
    #[serde(default)]
    port: Ported,
    feature: Option<Declared>,
}

#[derive(Debug, serde::Deserialize)]
struct Declared {}

#[derive(Debug, Default, serde::Deserialize)]
struct Ported {
    owns: Option<BTreeMap<String, Vec<String>>>,
}

impl From<Crate> for Documented {
    fn from(doc: Crate) -> Documented {
        Documented { doc, charter: Charter::Plain }
    }
}

impl Documented {
    const MANIFEST: &'static str = "Cargo.toml";

    pub fn read(path: &Location) -> Result<Documented, Undocumented> {
        let Documented { doc, .. } = Disk.read_text(path)?.decoded::<Json, Documented>()?;
        let spanned = doc.index.get(&doc.root).and_then(|root| root.span.as_ref());
        let started = spanned.map(|span| Location::new(span.filename.clone()));
        let folder = started.and_then(|file| file.parent()?.parent());
        let manifest = folder.ok_or_else(|| Undocumented::Rootless(path.clone()))?.join(Documented::MANIFEST);
        let charter = Charter::from(Disk.read_text(&manifest)?.decoded::<Toml, Manifest>()?.package.metadata);
        Ok(Documented { doc, charter })
    }
}

impl From<Metadata> for Charter {
    fn from(metadata: Metadata) -> Charter {
        match metadata {
            Metadata { feature: Some(Declared {}), .. } => Charter::Feature,
            Metadata { port: Ported { owns: Some(_) }, .. } => Charter::Port,
            Metadata { port: Ported { owns: None }, feature: None } => Charter::Plain,
        }
    }
}
