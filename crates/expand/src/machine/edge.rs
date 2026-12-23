use proc_macro2::TokenStream;
use quote::quote;

use crate::expansion::Expansion;
use crate::item::Item;
use crate::marks::{Marker, Settings};
use crate::refused::Refused;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Edge;

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
enum Setting {
    From,
    On,
    To,
    By,
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("an edge names `on = Input` and `by = function`, and may name `from` and `to`")]
    Undeclared,
    #[error("an edge joins two different states; Next = Self is the node's algebra")]
    Looped,
}

impl Expansion for Edge {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { name, own, marks, generic, .. } = item;
        let marked: Vec<Settings<Setting>> = marks.read(Marker::Edge)?;
        let edges = marked.iter().map(|settings| {
            let written = |setting| settings.valued::<Written>(setting);
            let (input, step) = written(Setting::On)?
                .zip(written(Setting::By)?)
                .ok_or_else(|| Refused::at(&name, Refusal::Undeclared))?;
            let source = written(Setting::From)?.unwrap_or_else(|| own.clone());
            let target = written(Setting::To)?.unwrap_or_else(|| own.clone());
            let looped = source.to_string() == target.to_string();
            let body = quote! {
                type Next = #target;

                fn take(self, input: #input) -> #target {
                    #step(self, input)
                }
            };
            let edge = generic.implemented(&quote!(::machine::Edge<#input> for #source), &body);
            (!looped).then(|| quote!(#edge)).ok_or_else(|| Refused::at(&input, Refusal::Looped))
        });
        edges.collect::<Result<TokenStream, Refused>>().map(Written::from)
    }
}
