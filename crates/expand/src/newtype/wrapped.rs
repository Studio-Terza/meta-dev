use quote::quote;
use syn::Expr;

use crate::expansion::Expansion;
use crate::item::{Field, Generic, Item, Shape};
use crate::marks::{Marker, Settings};
use crate::named::Named;
use crate::refused::Refused;
use crate::typed::Typed;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Wrapped {
    pub own: Written,
    pub generic: Generic,
    pub member: Named,
    pub inner: Typed,
    pub settings: Settings<Setting>,
}

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Setting {
    Checked,
    Strategy,
    From,
    Generate,
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("a newtype is a struct with exactly one field")]
    Several,
}

#[derive(Debug)]
pub(crate) struct Constructors;

#[derive(Debug)]
pub(crate) struct Strategy;

#[derive(Debug)]
pub(crate) struct Formatting;

#[derive(Debug)]
pub(crate) struct Deserializing;

#[derive(Debug)]
pub(crate) struct CheckedDeserializing;

#[derive(Debug)]
pub(crate) struct Serializing;

impl TryFrom<Item> for Wrapped {
    type Error = Refused;

    fn try_from(item: Item) -> Result<Wrapped, Refused> {
        let Item { name, own, marks, generic, shape, .. } = item;
        let settings = marks.read(Marker::Newtype)?;
        let sole = match &shape {
            Shape::Struct(fields) => <&[Field; 1]>::try_from(fields.as_ref()).into_iter().next(),
            Shape::Enum(_) | Shape::Union(_) => None,
        };
        let [field] = sole.ok_or_else(|| Refused::at(&name, Refusal::Several))?;
        Ok(Wrapped { own, generic, member: field.name.clone(), inner: field.held.clone(), settings })
    }
}

impl Expansion for Constructors {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Wrapped { own, generic, member, inner, settings } = Wrapped::try_from(item)?;
        let made = quote!(::core::result::Result<Self, <Self as ::newtype::Checked>::Error>);
        let (stored, kind, entries) = settings.said(Setting::Checked).map_or_else(
            || {
                let new = quote! {
                    #[must_use]
                    pub const fn new(inner: #inner) -> Self {
                        Self { #member: inner }
                    }
                };
                let newtype = quote! {
                    fn new(inner: Self::Inner) -> Self {
                        Self { #member: inner }
                    }
                };
                let entries = [
                    generic.implemented(&own, &new),
                    generic.implemented(&quote!(::newtype::Newtype for #own), &newtype),
                ];
                (quote!(::newtype::Inner), quote!(::newtype::kind::Unchecked), entries)
            },
            |_checked| {
                let new = quote! {
                    pub fn try_new(inner: #inner) -> #made {
                        <Self as ::newtype::Guarded>::try_new(inner)
                    }
                };
                let guarded = quote! {
                    fn try_new(inner: #inner) -> #made {
                        <Self as ::newtype::Checked>::checked(&inner)?;
                        ::core::result::Result::Ok(Self { #member: inner })
                    }
                };
                let entries = [
                    generic.implemented(&own, &new),
                    generic.implemented(&quote!(::newtype::Guarded for #own), &guarded),
                ];
                (quote!(::newtype::Validated), quote!(::newtype::kind::Checked), entries)
            },
        );
        let storing = generic.implemented(&quote!(::newtype::Stored for #own), &quote!(type Kind = #stored;));
        let validity = generic.implemented(&quote!(::newtype::kind::Validity for #own), &quote!(type Kind = #kind;));
        let taken = quote! {
            type Inner = #inner;

            fn taken(self) -> Self::Inner {
                self.#member
            }
        };
        let wrapping = generic.implemented(&quote!(::newtype::Wrapping for #own), &taken);
        Ok(quote!(#storing #(#entries)* #validity #wrapping).into())
    }
}

impl Expansion for Strategy {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Wrapped { own, generic, inner, settings, .. } = Wrapped::try_from(item)?;
        let arbitrary = quote!(::proptest::arbitrary::Arbitrary);
        let debugged = quote!(Self: ::core::fmt::Debug);
        let mapped = settings.said(Setting::Checked).map_or_else(
            || quote!(::proptest::strategy::Strategy::prop_map(inner, <Self as ::newtype::Newtype>::new)),
            |_checked| {
                quote! {
                    ::proptest::strategy::Strategy::prop_filter_map(
                        inner,
                        "the check refuses this value",
                        |value| ::newtype::Ignoring::ignoring(Self::try_new(value), ::newtype::Ignored::Refused),
                    )
                }
            },
        );
        let (required, parameters, source) = settings.valued::<Expr>(Setting::Strategy)?.map_or_else(
            || {
                let required = vec![
                    debugged.clone(),
                    quote!(#inner: #arbitrary + 'static),
                    quote!(<#inner as #arbitrary>::Strategy: 'static),
                ];
                let source = quote!(let inner = ::proptest::arbitrary::any_with::<#inner>(parameters););
                (required, quote!(<#inner as #arbitrary>::Parameters), source)
            },
            |strategy| {
                let source = quote!(let _ = parameters; let inner = #strategy;);
                (vec![debugged.clone(), quote!(Self: 'static)], quote!(()), source)
            },
        );
        let body = quote! {
            type Parameters = #parameters;
            type Strategy = ::proptest::strategy::BoxedStrategy<Self>;

            fn arbitrary_with(parameters: Self::Parameters) -> Self::Strategy {
                #source
                ::proptest::strategy::Strategy::boxed(#mapped)
            }
        };
        Ok(generic.bounded(required.into_iter().map(Written::from)).implemented(&quote!(#arbitrary for #own), &body))
    }
}

impl Expansion for Formatting {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Wrapped { own, generic, member, inner, .. } = Wrapped::try_from(item)?;
        let display = quote!(::core::fmt::Display);
        let body = quote! {
            fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                #display::fmt(&self.#member, formatter)
            }
        };
        Ok(generic.bounded([quote!(#inner: #display).into()]).implemented(&quote!(#display for #own), &body))
    }
}

impl Deserializing {
    fn deserialized(wrapped: Wrapped, required: Vec<Written>, built: &Written) -> Written {
        let Wrapped { own, generic, inner, .. } = wrapped;
        let deserialize = quote!(::serde::Deserialize<'newtype>);
        let body = quote! {
            fn deserialize<Arriving: ::serde::Deserializer<'newtype>>(
                arriving: Arriving,
            ) -> ::core::result::Result<Self, Arriving::Error> {
                let read = <#inner as #deserialize>::deserialize(arriving);
                #built
            }
        };
        let bounds = [quote!(#inner: #deserialize).into()].into_iter().chain(required);
        generic.lent().bounded(bounds).implemented(&quote!(#deserialize for #own), &body)
    }
}

impl Expansion for Deserializing {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let built = quote!(::core::result::Result::map(read, <Self as ::newtype::Newtype>::new)).into();
        Ok(Deserializing::deserialized(Wrapped::try_from(item)?, Vec::new(), &built))
    }
}

impl Expansion for CheckedDeserializing {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let built = quote! {
            ::core::result::Result::and_then(read, |inner| {
                ::core::result::Result::map_err(
                    <Self as ::newtype::Guarded>::try_new(inner),
                    <Arriving::Error as ::serde::de::Error>::custom,
                )
            })
        };
        let guarded = quote!(Self: ::newtype::Guarded).into();
        Ok(Deserializing::deserialized(Wrapped::try_from(item)?, vec![guarded], &built.into()))
    }
}

impl Expansion for Serializing {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Wrapped { own, generic, member, inner, .. } = Wrapped::try_from(item)?;
        let origin = quote!(::json_ports::Ours);
        let provenance =
            generic.implemented(&quote!(::json_ports::Provenance for #own), &quote!(type Origin = #origin;));
        let serialize = quote!(::serde::Serialize);
        let body = quote! {
            fn serialize<Leaving: ::serde::Serializer>(
                &self,
                leaving: Leaving,
            ) -> ::core::result::Result<Leaving::Ok, Leaving::Error> {
                #serialize::serialize(&self.#member, leaving)
            }
        };
        let serialized =
            generic.bounded([quote!(#inner: #serialize).into()]).implemented(&quote!(#serialize for #own), &body);
        Ok(quote!(#provenance #serialized).into())
    }
}
