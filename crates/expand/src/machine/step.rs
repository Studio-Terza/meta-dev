use quote::quote;
use syn::ExprPath;

use crate::expansion::Expansion;
use crate::item::{Field, Fields, Item, Shape};
use crate::marks::{Bare, Marker, Settings};
use crate::named::{Made, Named};
use crate::refused::Refused;
use crate::typed::Typed;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Step;

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Setting {
    Next,
    #[strum(serialize = "by")]
    By,
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("a state names where it goes and the step that takes it there: #[state(Next = Type, by = Host::step)]")]
    Unmarked,
    #[error("a state marks the fields it asks with #[asks], one at least")]
    Unasked,
    #[error("a state is a struct with named fields")]
    Unnamed,
}

#[derive(Debug)]
struct Asked {
    asks: Written,
    asking: Written,
    answered: Written,
}

impl Asked {
    fn both(self, outer: Asked) -> Asked {
        let Asked { asks, asking, answered } = self;
        let Asked { asks: first, asking: asked, answered: heard } = outer;
        Asked {
            asks: quote!(::machine::Both<#first, #asks>).into(),
            asking: quote!(::machine::Both(#asked, #asking)).into(),
            answered: quote!(::machine::Both(#heard, #answered)).into(),
        }
    }
}

impl Expansion for Step {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { name, own, marks, generic, shape, .. } = item;
        let settings: Settings<Setting> = marks.read(Marker::State)?;
        let unmarked = || Refused::at(&name, Refusal::Unmarked);
        let next: Typed = settings.valued(Setting::Next)?.ok_or_else(unmarked)?;
        let by: ExprPath = settings.valued(Setting::By)?.ok_or_else(unmarked)?;
        let Shape::Struct(Fields::Named(fields)) = &shape else { return Err(Refused::at(&name, Refusal::Unnamed)) };
        let marked = fields.iter().map(|field| {
            let asks: Vec<Bare> = field.marks.read(Marker::Asks)?;
            Ok(asks.first().map(|_asked| field))
        });
        let asked: Vec<&Field> = marked.filter_map(Result::transpose).collect::<Result<_, Refused>>()?;
        let heard: Vec<Named> = asked.iter().map(|field| Named::from(Made::Heard(&field.name))).collect();
        let each = asked.iter().zip(&heard).rev().map(|(Field { name: field, held, .. }, answer)| Asked {
            asks: quote!(#held).into(),
            asking: quote!(::core::clone::Clone::clone(&self.#field)).into(),
            answered: quote!(#answer).into(),
        });
        let Asked { asks, asking, answered } =
            each.reduce(Asked::both).ok_or_else(|| Refused::at(&name, Refusal::Unasked))?;
        let body = quote! {
            type Asks = #asks;
            type Next = #next;

            fn asks(&self) -> #asks {
                #asking
            }

            fn next(self, #answered: <#asks as ::machine::Request>::Answer) -> #next {
                #by(self, #(#heard),*)
            }
        };
        Ok(generic.implemented(&quote!(::machine::State for #own), &body))
    }
}
