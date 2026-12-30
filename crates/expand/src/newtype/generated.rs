use std::mem;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{Data, DeriveInput, Error, Fields, Generics, Ident, Token, Type, Variant};
use syn::{WherePredicate, parse_quote};

use crate::Expansion;
use crate::newtype::settings::{Checking, Settings};
use crate::newtype::wrapped::Strategy;

#[derive(Debug)]
pub struct Generating;

impl Expansion for Generating {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let settings = Settings::declared(&input.attrs)?;
        let generated = Generated::from(&input);
        match (settings.generated(), &input.data) {
            (Some(strategy), _) => Ok(generated.implemented(Vec::new(), &strategy)),
            (None, Data::Struct(shape)) => {
                let drawn = Drawn::from(&shape.fields);
                settings.constructed(&drawn.names()).map_or_else(
                    || Strategy::expansion(input.clone()),
                    |built| Ok(generated.implemented(drawn.required(), &drawn.generating(&built, settings.checking()))),
                )
            }
            (None, shape) => match (settings.constructed(&[]), shape) {
                (Some(_), _) => Err(Error::new_spanned(&input.ident, Generated::CONSTRUCTED_ENUM)),
                (None, Data::Enum(chosen)) => generated.enumerated(&chosen.variants),
                (None, Data::Struct(_) | Data::Union(_)) => Strategy::expansion(input.clone()),
            },
        }
    }
}

struct Generated<'input> {
    ident: &'input Ident,
    generics: &'input Generics,
}

struct Drawn<'input>(Vec<&'input Type>);

impl Generated<'_> {
    const CONSTRUCTED_ENUM: &str = "`from` names a struct's constructor; an enum generates its variants";
    const EMPTY_ENUM: &str = "an enum with no variants has no values to generate";

    fn enumerated(&self, variants: &Punctuated<Variant, Token![,]>) -> syn::Result<TokenStream> {
        let drawn: Vec<(TokenStream, Vec<WherePredicate>)> = variants
            .iter()
            .map(|Variant { ident, fields, .. }| {
                let drawn = Drawn::from(fields);
                let members = fields.members();
                let names = drawn.names();
                let built = quote!(Self::#ident { #(#members: #names),* });
                (drawn.generating(&built, Checking::Unchecked), drawn.required())
            })
            .collect();
        let strategies = drawn.iter().map(|(strategy, _)| strategy);
        let union = quote! {
            ::proptest::strategy::Union::new([
                #(::proptest::strategy::Strategy::boxed(#strategies)),*
            ])
        };
        let required = drawn.iter().flat_map(|(_, required)| required.iter().cloned()).collect();
        variants
            .first()
            .map(|_| self.implemented(required, &union))
            .ok_or_else(|| Error::new_spanned(self.ident, Self::EMPTY_ENUM))
    }

    fn implemented(&self, required: Vec<WherePredicate>, strategy: &TokenStream) -> TokenStream {
        let name = self.ident;
        let mut generics = self.generics.clone();
        let predicates = &mut generics.make_where_clause().predicates;
        *predicates = mem::take(predicates)
            .into_iter()
            .chain([parse_quote!(Self: ::core::fmt::Debug + 'static)])
            .chain(required)
            .collect();
        let (implemented, arguments, bounds) = generics.split_for_impl();
        quote! {
            impl #implemented ::proptest::arbitrary::Arbitrary for #name #arguments #bounds {
                type Parameters = ();
                type Strategy = ::proptest::strategy::BoxedStrategy<Self>;

                fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
                    ::proptest::strategy::Strategy::boxed(#strategy)
                }
            }
        }
    }
}

impl<'input> From<&'input DeriveInput> for Generated<'input> {
    fn from(input: &'input DeriveInput) -> Generated<'input> {
        Generated { ident: &input.ident, generics: &input.generics }
    }
}

impl<'input> From<&'input Fields> for Drawn<'input> {
    fn from(fields: &'input Fields) -> Drawn<'input> {
        Drawn(fields.iter().map(|field| &field.ty).collect())
    }
}

impl Drawn<'_> {
    fn names(&self) -> Vec<Ident> {
        (0..self.0.len()).map(|index| format_ident!("drawn{}", index)).collect()
    }

    fn required(&self) -> Vec<WherePredicate> {
        let each = self.0.iter().map(|ty| {
            vec![
                parse_quote!(#ty: ::proptest::arbitrary::Arbitrary + 'static),
                parse_quote!(<#ty as ::proptest::arbitrary::Arbitrary>::Strategy: 'static),
            ]
        });
        each.collect::<Vec<Vec<WherePredicate>>>().concat()
    }

    fn generating(&self, built: &TokenStream, checking: Checking) -> TokenStream {
        let (types, names) = (&self.0, self.names());
        let source = types.first().map_or_else(
            || quote!(::proptest::strategy::Just(())),
            |_| quote!((#(::proptest::arbitrary::any::<#types>(),)*)),
        );
        let kept = Drawn::kept(built, checking);
        quote! {
            ::proptest::strategy::Strategy::prop_filter_map(
                #source,
                "the constructor refuses this value",
                |(#(#names,)*)| #kept,
            )
        }
    }

    fn kept(built: &TokenStream, checking: Checking) -> TokenStream {
        match checking {
            Checking::Unchecked => quote!(::core::option::Option::Some(#built)),
            Checking::Checked => quote! {
                match #built {
                    ::core::result::Result::Ok(made) => ::core::option::Option::Some(made),
                    ::core::result::Result::Err(_) => ::core::option::Option::None,
                }
            },
        }
    }
}
