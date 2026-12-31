use std::iter;

use expand::Expansion;
use file_ports::{Disk, Files, Kind, Location};
use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Error, LitStr};

#[derive(Debug)]
pub struct Embedded;

impl Embedded {
    const ATTRIBUTE: &'static str = "embedded";
    const UNMARKED: &'static str = "an embedded tree names its folder: #[embedded(\"folder\")]";

    fn walked(relative: &LitStr, base: &Location) -> syn::Result<Vec<Location>> {
        let span = relative.span();
        let listed = |directories: Vec<&Location>| -> syn::Result<Vec<Location>> {
            let lists = directories.into_iter().map(|directory| Disk.entries(directory));
            let entries = lists.collect::<Result<Vec<Vec<Location>>, _>>();
            Ok(entries.map_err(|failure| Error::new(span, failure))?.into_iter().flatten().collect())
        };
        let root = base.join(relative.value());
        let levels = iter::successors(Some(listed(vec![&root])), |level| match level {
            Ok(entries) => {
                let directories: Vec<&Location> =
                    entries.iter().filter(|entry| matches!(Disk.kind(entry), Kind::Directory)).collect();
                directories.first().map(|_deeper| listed(directories.clone()))
            }
            Err(_unlisted) => None,
        });
        let entries: Vec<Vec<Location>> = levels.collect::<syn::Result<_>>()?;
        let kept = entries.into_iter().flatten().filter(|entry| matches!(Disk.kind(entry), Kind::File | Kind::Link));
        kept.map(|entry| entry.strip_prefix(base).map_err(|outside| Error::new(span, outside))).collect()
    }
}

impl Expansion for Embedded {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let name = &input.ident;
        let marked = input.attrs.iter().find(|attribute| attribute.path().is_ident(Embedded::ATTRIBUTE));
        let relative: LitStr = marked.ok_or_else(|| Error::new_spanned(name, Embedded::UNMARKED))?.parse_args()?;
        let calling = name.span().local_file().map(Location::from);
        let base = calling.and_then(|file| file.parent()).unwrap_or_default();
        let found = Embedded::walked(&relative, &base)?;
        let entries = found.iter().map(|path| {
            let shown = path.display().to_string();
            quote!((::file_ports::Location::from(#shown), ::file_ports::Text::new(::std::string::String::from(include_str!(#shown)))))
        });
        let shown = base.display().to_string();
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
}
