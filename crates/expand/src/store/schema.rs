use file_ports::{Files, Location};
use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{DeriveInput, Error, Ident, LitStr, Result, parse2};

#[derive(Debug)]
pub struct Schema {
    name: Ident,
    relative: LitStr,
}

impl Parse for Schema {
    fn parse(input: ParseStream<'_>) -> Result<Schema> {
        let derived = input.parse::<DeriveInput>()?;
        let marked = derived.attrs.iter().find(|attribute| attribute.path().is_ident(Schema::ATTRIBUTE));
        let relative = marked.ok_or_else(|| Error::new_spanned(&derived.ident, Schema::UNMARKED))?.parse_args()?;
        Ok(Schema { name: derived.ident, relative })
    }
}

impl Schema {
    const ATTRIBUTE: &'static str = "schema";
    const UNMARKED: &'static str = "a schema names the file holding its statements: #[schema(\"schema.sql\")]";

    #[must_use]
    pub fn read(tokens: TokenStream, files: &impl Files, base: &Location) -> TokenStream {
        match parse2::<Schema>(tokens).and_then(|schema| schema.expansion(files, base)) {
            Ok(expansion) => expansion,
            Err(error) => error.to_compile_error(),
        }
    }

    fn expansion(self, files: &impl Files, base: &Location) -> Result<TokenStream> {
        let span = self.name.span();
        let read = files.read_text(&base.join(self.relative.value()));
        let text = read.map_err(|unread| Error::new(span, unread))?;
        let (name, sql) = (&self.name, text.as_ref());
        Ok(quote! {
            impl ::store_ports::Schema for #name {
                fn sql() -> ::store_ports::Sql {
                    ::store_ports::Sql::new(#sql)
                }
            }
        })
    }
}
