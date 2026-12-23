use std::iter;

use file_ports::{Files, Kind, Location, Text};
use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{DeriveInput, Error, Ident, LitStr, Result, Token, parse2};

#[derive(Debug)]
pub struct Embedded {
    name: Ident,
    named: Punctuated<LitStr, Token![,]>,
}

impl Parse for Embedded {
    fn parse(input: ParseStream<'_>) -> Result<Embedded> {
        let derived = input.parse::<DeriveInput>()?;
        let marked = derived.attrs.iter().find(|attribute| attribute.path().is_ident(Embedded::ATTRIBUTE));
        let listed = marked.ok_or_else(|| Error::new_spanned(&derived.ident, Embedded::UNMARKED))?;
        let named = listed.parse_args_with(Punctuated::parse_terminated)?;
        Ok(Embedded { name: derived.ident, named })
    }
}

impl Embedded {
    const ATTRIBUTE: &'static str = "embedded";
    const UNMARKED: &'static str =
        "an embedded tree names the files and folders it holds: #[embedded(\"folder\", \"file.txt\")]";

    #[must_use]
    pub fn read(tokens: TokenStream, files: &impl Files, base: &Location) -> TokenStream {
        match parse2::<Embedded>(tokens).and_then(|embedded| embedded.expansion(files, base)) {
            Ok(expansion) => expansion,
            Err(error) => error.to_compile_error(),
        }
    }

    fn expansion(self, files: &impl Files, base: &Location) -> Result<TokenStream> {
        let mut found = self.walked(files, base)?;
        found.sort();
        let span = self.name.span();
        let read = found.iter().map(|path| {
            let text = files.read_text(&base.join(path.display().to_string()));
            text.map(|held| (path, held)).map_err(|unread| Error::new(span, unread))
        });
        let held: Vec<(&Location, Text)> = read.collect::<Result<_>>()?;
        let entries = held.iter().map(|(path, text)| {
            let (shown, spelled) = (path.display().to_string(), text.read());
            quote!((::file_ports::Location::from(#shown), ::file_ports::Text::new(::std::string::String::from(#spelled))))
        });
        let shown = base.display().to_string();
        let name = &self.name;
        Ok(quote! {
            impl ::test_failure::Embedded for #name {
                fn tree() -> ::test_failure::Tree {
                    ::test_failure::Tree::new(
                        ::file_ports::Location::from(#shown),
                        ::std::collections::BTreeMap::from([#(#entries),*]),
                    )
                }
            }
        })
    }

    fn walked(&self, files: &impl Files, base: &Location) -> Result<Vec<Location>> {
        let span = self.name.span();
        let listed = |directories: Vec<&Location>| -> Result<Vec<Location>> {
            let entered = |directory| files.entries(directory).map_err(|failure| Error::new(span, failure));
            let lists = directories.into_iter().map(entered).collect::<Result<Vec<Vec<Location>>>>();
            lists.map(|entries| entries.into_iter().flatten().collect())
        };
        let held = |entry: &Location| matches!(files.kind(entry), Kind::File | Kind::Link);
        let roots: Vec<Location> = self.named.iter().map(|named| base.join(named.value())).collect();
        let (named, folders): (Vec<&Location>, Vec<&Location>) = roots.iter().partition(|root| held(root));
        let levels = iter::successors(Some(listed(folders)), |level| match level {
            Ok(entries) => {
                let directories: Vec<&Location> =
                    entries.iter().filter(|entry| matches!(files.kind(entry), Kind::Directory)).collect();
                directories.first().map(|_deeper| listed(directories.clone()))
            }
            Err(_unlisted) => None,
        });
        let entries: Vec<Vec<Location>> = levels.collect::<Result<_>>()?;
        let kept = entries.into_iter().flatten().filter(|entry| held(entry));
        let found = kept.chain(named.into_iter().cloned());
        found.map(|entry| entry.strip_prefix(base).map_err(|outside| Error::new(span, outside))).collect()
    }
}
