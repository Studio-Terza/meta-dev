use std::iter;

use file_ports::{FileFailure, Files, Kind, Location, Text};
use quote::quote;

use crate::expansion::Embedding;
use crate::item::Item;
use crate::marks::{Listed, Marker, Worded};
use crate::refused::Refused;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Embedded;

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("an embedded tree names the files and folders it holds: #[embedded(\"folder\", \"file.txt\")]")]
    Unmarked,
}

impl Embedded {
    fn walked(roots: &[Location], files: &impl Files) -> Result<Vec<Location>, FileFailure> {
        let held = |entry: &Location| matches!(files.kind(entry), Kind::File | Kind::Link);
        let inside = |entries: &[Location]| -> Result<Vec<Location>, FileFailure> {
            let folders = entries.iter().filter(|entry| !held(entry));
            let lists = folders.map(|folder| files.entries(folder)).collect::<Result<Vec<_>, _>>();
            lists.map(|listed| listed.into_iter().flatten().collect())
        };
        let levels = iter::successors(Some(Ok(roots.to_vec())), |level| match level {
            Ok(entries) => entries.first().map(|_entry| inside(entries)),
            Err(_unlisted) => None,
        });
        let entries: Vec<Vec<Location>> = levels.collect::<Result<_, _>>()?;
        Ok(entries.into_iter().flatten().filter(|entry| held(entry)).collect())
    }
}

impl Embedding for Embedded {
    fn embedding(item: Item, files: &impl Files, base: &Location) -> Result<Written, Refused> {
        let Item { name, marks, .. } = item;
        let marked: Vec<Listed<Worded>> = marks.read(Marker::Embedded)?;
        let named = marked.into_iter().next().ok_or_else(|| Refused::at(&name, Refusal::Unmarked))?;
        let roots: Vec<Location> = named.into_iter().map(|root| base.join(&Text::from(&root))).collect();
        let walked = Embedded::walked(&roots, files).map_err(|unread| Refused::at(&name, unread))?;
        let read = walked.iter().map(|path| {
            let relative = path.strip_prefix(base).map_err(|outside| Refused::at(&name, outside))?;
            let text = files.read_text(path).map_err(|unread| Refused::at(&name, unread))?;
            let (shown, spelled) = (relative.to_string(), text.as_ref());
            Ok(quote!((::file_ports::Location::from(#shown), ::file_ports::Text::from(#spelled))))
        });
        let entries = read.collect::<Result<Vec<_>, Refused>>()?;
        let shown = base.to_string();
        let expansion = quote! {
            impl ::test_failure::Embedded for #name {
                fn tree() -> ::test_failure::Tree {
                    ::test_failure::Tree::new(
                        ::file_ports::Location::from(#shown),
                        ::std::collections::BTreeMap::from([#(#entries),*]),
                    )
                }
            }
        };
        Ok(expansion.into())
    }
}
