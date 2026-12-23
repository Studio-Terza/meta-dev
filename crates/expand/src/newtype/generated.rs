use quote::quote;
use syn::Expr;

use crate::expansion::Expansion;
use crate::item::{Fields, Item, Shape};
use crate::marks::{Marker, Settings};
use crate::named::{Made, Named};
use crate::newtype::wrapped::{Setting, Strategy};
use crate::refused::Refused;
use crate::typed::Typed;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Generating;

#[derive(Debug)]
struct Drawn {
    source: Written,
    names: Vec<Named>,
    required: Vec<Written>,
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("`from` names a struct's constructor; an enum generates its variants")]
    Constructed,
    #[error("an enum with no variants has no values to generate")]
    Empty,
}

impl Generating {
    fn arbitrary(item: Item, required: Vec<Written>, strategy: &Written) -> Written {
        let Item { own, generic, .. } = item;
        let bounds = [quote!(Self: ::core::fmt::Debug + 'static).into()].into_iter().chain(required);
        let body = quote! {
            type Parameters = ();
            type Strategy = ::proptest::strategy::BoxedStrategy<Self>;

            fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
                ::proptest::strategy::Strategy::boxed(#strategy)
            }
        };
        generic.bounded(bounds).implemented(&quote!(::proptest::arbitrary::Arbitrary for #own), &body)
    }

    fn filtered(drawn: &Drawn, kept: &Written) -> Written {
        let Drawn { source, names, .. } = drawn;
        let filtered = quote! {
            ::proptest::strategy::Strategy::prop_filter_map(
                #source,
                ::std::string::ToString::to_string(&::newtype::Ignored::Refused),
                |(#(#names,)*)| #kept,
            )
        };
        filtered.into()
    }
}

impl Expansion for Generating {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let settings: Settings<Setting> = item.marks.read(Marker::Newtype)?;
        let constructor = settings.valued::<Expr>(Setting::From)?;
        match (settings.valued::<Expr>(Setting::Generate)?, constructor, &item.shape) {
            (Some(generate), _, _) => Ok(Generating::arbitrary(item, Vec::new(), &quote!(#generate()).into())),
            (None, Some(from), Shape::Struct(fields)) => {
                let drawn = Drawn::from(fields);
                let names = &drawn.names;
                let built = quote!(#from(#(#names),*));
                let kept = settings.said(Setting::Checked).map_or_else(
                    || quote!(::core::option::Option::Some(#built)),
                    |_checked| {
                        quote! {
                            match #built {
                                ::core::result::Result::Ok(made) => ::core::option::Option::Some(made),
                                ::core::result::Result::Err(_) => ::core::option::Option::None,
                            }
                        }
                    },
                );
                let strategy = Generating::filtered(&drawn, &kept.into());
                Ok(Generating::arbitrary(item, drawn.required, &strategy))
            }
            (None, Some(_), Shape::Enum(_) | Shape::Union(_)) => Err(Refused::at(&item.name, Refusal::Constructed)),
            (None, None, Shape::Enum(branches)) => {
                branches.first().ok_or_else(|| Refused::at(&item.name, Refusal::Empty))?;
                let drawn: Vec<Drawn> = branches.iter().map(|branch| Drawn::from(&branch.fields)).collect();
                let strategies = branches.iter().zip(&drawn).map(|(branch, held)| {
                    let (name, names) = (&branch.name, &held.names);
                    let members = branch.fields.as_ref().iter().map(|field| &field.name);
                    let built = quote!(::core::option::Option::Some(Self::#name { #(#members: #names),* }));
                    Generating::filtered(held, &built.into())
                });
                let union = quote! {
                    ::proptest::strategy::Union::new([
                        #(::proptest::strategy::Strategy::boxed(#strategies)),*
                    ])
                };
                let required = drawn.into_iter().flat_map(|held| held.required).collect();
                Ok(Generating::arbitrary(item, required, &union.into()))
            }
            (None, None, Shape::Struct(_) | Shape::Union(_)) => Strategy::expansion(item),
        }
    }
}

impl From<&Fields> for Drawn {
    fn from(fields: &Fields) -> Drawn {
        let types: Vec<&Typed> = fields.as_ref().iter().map(|field| &field.held).collect();
        let source = types.first().map_or_else(
            || quote!(::proptest::strategy::Just(())),
            |_| quote!((#(::proptest::arbitrary::any::<#types>(),)*)),
        );
        let required = types.iter().flat_map(|held| {
            [
                quote!(#held: ::proptest::arbitrary::Arbitrary + 'static).into(),
                quote!(<#held as ::proptest::arbitrary::Arbitrary>::Strategy: 'static).into(),
            ]
        });
        Drawn {
            source: source.into(),
            names: (0..types.len()).map(|index| Named::from(Made::Drawn(index))).collect(),
            required: required.collect(),
        }
    }
}
