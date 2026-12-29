use std::iter;

use file_ports::{Files, Kind, Location};
use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Error, Ident, LitStr};

#[derive(Debug)]
pub struct Embedded {
    name: Ident,
    relative: LitStr,
}

impl syn::parse::Parse for Embedded {
    fn parse(input: syn::parse::ParseStream<'_>) -> syn::Result<Embedded> {
        let derived = input.parse::<DeriveInput>()?;
        let marked = derived.attrs.iter().find(|attribute| attribute.path().is_ident(Embedded::ATTRIBUTE));
        let relative = marked.ok_or_else(|| Error::new_spanned(&derived.ident, Embedded::UNMARKED))?.parse_args()?;
        Ok(Embedded { name: derived.ident, relative })
    }
}

impl Embedded {
    const ATTRIBUTE: &'static str = "embedded";
    const UNMARKED: &'static str = "an embedded tree names its folder: #[embedded(\"folder\")]";

    #[must_use]
    pub fn read(tokens: TokenStream, files: &impl Files, base: &Location) -> TokenStream {
        match syn::parse2::<Embedded>(tokens).and_then(|embedded| embedded.expansion(files, base)) {
            Ok(expansion) => expansion,
            Err(error) => error.to_compile_error(),
        }
    }

    fn expansion(self, files: &impl Files, base: &Location) -> syn::Result<TokenStream> {
        let mut found = self.walked(files, base)?;
        found.sort();
        let entries = found.iter().map(|path| {
            let shown = path.display().to_string();
            quote!((::file_ports::Location::from(#shown), ::file_ports::Text::new(::std::string::String::from(include_str!(#shown)))))
        });
        let shown = base.display().to_string();
        let name = &self.name;
        Ok(quote! {
            impl ::test_failure::Embedded for #name {
                fn base() -> ::file_ports::Location {
                    ::file_ports::Location::from(#shown)
                }

                fn files() -> ::std::collections::BTreeMap<::file_ports::Location, ::file_ports::Text> {
                    ::std::collections::BTreeMap::from([#(#entries),*])
                }
            }
        })
    }

    fn walked(&self, files: &impl Files, base: &Location) -> syn::Result<Vec<Location>> {
        let span = self.relative.span();
        let listed = |directories: Vec<&Location>| -> syn::Result<Vec<Location>> {
            let lists = directories.into_iter().map(|directory| files.entries(directory));
            let entries = lists.collect::<Result<Vec<Vec<Location>>, _>>();
            Ok(entries.map_err(|failure| Error::new(span, failure))?.into_iter().flatten().collect())
        };
        let root = base.join(self.relative.value());
        let levels = iter::successors(Some(listed(vec![&root])), |level| match level {
            Ok(entries) => {
                let directories: Vec<&Location> =
                    entries.iter().filter(|entry| matches!(files.kind(entry), Kind::Directory)).collect();
                directories.first().map(|_deeper| listed(directories.clone()))
            }
            Err(_unlisted) => None,
        });
        let entries: Vec<Vec<Location>> = levels.collect::<syn::Result<_>>()?;
        let kept = entries.into_iter().flatten().filter(|entry| matches!(files.kind(entry), Kind::File | Kind::Link));
        kept.map(|entry| entry.strip_prefix(base).map_err(|outside| Error::new(span, outside))).collect()
    }
}
