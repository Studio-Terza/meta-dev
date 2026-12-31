use digest_ports::Digested;
use file_ports::{Disk, FileFailure, Files, Location};
use json_ports::{Foreign, Json, Provenance};
use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::Ident;

use super::unexpanded::Unexpanded;

#[derive(Debug, serde::Deserialize)]
pub struct Entry {
    describe: Describe,
}

#[derive(Debug, serde::Deserialize)]
struct Describe {
    columns: Vec<Column>,
    parameters: Parameters,
    nullable: Vec<Option<bool>>,
}

#[derive(Debug, serde::Deserialize)]
enum Parameters {
    Right(usize),
}

#[derive(Debug, serde::Deserialize)]
struct Column {
    name: String,
    type_info: Storage,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
enum Storage {
    Integer,
    Text,
    #[serde(other)]
    Unmapped,
}

#[derive(Debug)]
pub struct Selected {
    ident: Ident,
    taken: TokenStream,
}

impl Entry {
    const DIRECTORY: &'static str = ".sqlx";

    pub fn found(sql: &str) -> Result<Entry, Unexpanded> {
        let path = Location::from(Self::DIRECTORY).join(format!("query-{}.json", Digested::of(sql.as_bytes())));
        let text = Disk.read_text(&path).map_err(|failed| match failed {
            FileFailure::Missing(_) => Unexpanded::Uncached(path.clone()),
            FileFailure::Failed(_) => Unexpanded::Unread { path: path.clone(), source: failed },
        })?;
        text.decoded::<Json, Entry>().map_err(|failed| Unexpanded::Unparsed { path, source: failed })
    }

    pub fn selected(self, bound: &[Ident]) -> Result<Vec<Selected>, Unexpanded> {
        let Describe { columns, parameters: Parameters::Right(wanted), nullable } = self.describe;
        let given = bound.len();
        let selected = columns.into_iter().zip(nullable).map(|(Column { name, type_info }, null)| {
            let storage = match type_info {
                Storage::Integer => Ok(quote!(::store_ports::Integral)),
                Storage::Text => Ok(quote!(::store_ports::Textual)),
                Storage::Unmapped => Err(Unexpanded::Unmapped(name.clone())),
            }?;
            let taken = if null == Some(false) {
                quote!(values.taken::<#storage>())
            } else {
                quote!(values.possible::<#storage>())
            };
            let ident = syn::parse_str(&name).map_err(|failed| Unexpanded::Unnamed { name, source: failed })?;
            Ok(Selected { ident, taken })
        });
        if wanted == given { selected.collect() } else { Err(Unexpanded::Unbound { wanted, given }) }
    }
}

impl Provenance for Entry {
    type Origin = Foreign;
}

impl ToTokens for Selected {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Selected { ident, taken } = self;
        quote!(#ident: ::core::convert::Into::into(#taken?)).to_tokens(tokens);
    }
}
