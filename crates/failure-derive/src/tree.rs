use file_ports::{Disk, FileFailure, Files, Kind, Location};
use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{DeriveInput, Error, Ident, LitStr};

#[derive(Debug)]
pub struct Embedded {
    ident: Ident,
    base: Location,
    files: Vec<Location>,
}

impl Embedded {
    const ATTRIBUTE: &'static str = "embedded";
    const UNMARKED: &'static str = "an embedded tree names its folder: #[embedded(\"folder\")]";

    fn below(directory: &Location) -> Result<Vec<Location>, FileFailure> {
        let listed = Disk.entries(directory)?.into_iter().map(|entry| match Disk.kind(&entry) {
            Kind::Directory => Embedded::below(&entry),
            Kind::File | Kind::Link | Kind::Missing => Ok(vec![entry]),
        });
        listed.collect::<Result<Vec<Vec<Location>>, FileFailure>>().map(|levels| levels.concat())
    }
}

impl Parse for Embedded {
    fn parse(input: ParseStream<'_>) -> syn::Result<Embedded> {
        let DeriveInput { attrs, ident, .. } = input.parse()?;
        let marked = attrs.iter().find(|attribute| attribute.path().is_ident(Embedded::ATTRIBUTE));
        let folder: LitStr = marked.ok_or_else(|| Error::new_spanned(&ident, Embedded::UNMARKED))?.parse_args()?;
        let calling = ident.span().local_file().map(Location::from);
        let base = calling.and_then(|file| file.parent()).unwrap_or_default();
        let found =
            Embedded::below(&base.join(folder.value())).map_err(|failure| Error::new(folder.span(), failure))?;
        let beside = found.iter().map(|path| path.strip_prefix(&base));
        let files = beside.collect::<Result<_, _>>().map_err(|outside| Error::new(folder.span(), outside))?;
        Ok(Embedded { ident, base, files })
    }
}

impl ToTokens for Embedded {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Embedded { ident, base, files } = self;
        let beside = base.display().to_string();
        let paths: Vec<String> = files.iter().map(|path| path.display().to_string()).collect();
        quote! {
            impl ::test_failure::Embedded for #ident {
                fn base() -> ::file_ports::Location {
                    ::file_ports::Location::from(#beside)
                }

                fn files() -> ::std::collections::BTreeMap<::file_ports::Location, ::file_ports::Text> {
                    ::std::collections::BTreeMap::from([#((
                        ::file_ports::Location::from(#paths),
                        ::file_ports::Text::new(::std::string::String::from(include_str!(#paths))),
                    )),*])
                }
            }
        }
        .to_tokens(tokens);
    }
}
