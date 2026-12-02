use std::iter;

use syn::spanned::Spanned;
use syn::{FnArg, GenericArgument, ItemImpl, Macro, PathArguments, Signature, Type, TypePath};

use crate::finding::Found;
use crate::gate::Gate;
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::style;

#[derive(Debug, Default)]
pub(crate) struct VecOutParams {
    found: Vec<Found>,
}

impl VecOutParams {
    const FIX: &'static str = "give the collection a type that owns its rules";

    fn vec_out(parameter: &Type) -> Option<&syn::PathSegment> {
        let unwrapped = iter::successors(Some(parameter), |layer| {
            VecOutParams::last_named(layer, "Option")
                .and_then(|option| match &option.arguments {
                    PathArguments::AngleBracketed(arguments) => arguments.args.first(),
                    PathArguments::None | PathArguments::Parenthesized(_) => None,
                })
                .and_then(|argument| match argument {
                    GenericArgument::Type(inner) => Some(inner),
                    _ => None,
                })
        });
        match unwrapped.last()? {
            Type::Reference(reference) => {
                reference.mutability.and_then(|_| VecOutParams::last_named(&reference.elem, "Vec"))
            }
            _ => None,
        }
    }

    fn last_named<'ty>(ty: &'ty Type, name: &str) -> Option<&'ty syn::PathSegment> {
        match ty {
            Type::Path(TypePath { path, .. }) => path.segments.last().filter(|segment| segment.ident == name),
            _ => None,
        }
    }
}

#[derive::hooked]
impl Hooks for VecOutParams {
    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        Descent::from(Gate::inherent(item).only(Gate::Entered))
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
        Expanded::Statements
    }

    fn signature(&mut self, signature: &Signature) -> Descent {
        let name = &signature.ident;
        let parameters = signature.inputs.iter().filter_map(|input| match input {
            FnArg::Typed(typed) => Some(typed),
            FnArg::Receiver(_) => None,
        });
        let out = parameters.filter(|parameter| VecOutParams::vec_out(&parameter.ty).is_some());
        let found: Vec<Found> = out
            .map(|parameter| Found::spanned(parameter.pat.span(), format_args!("fn {name}"), VecOutParams::FIX))
            .collect();
        self.found.extend(found);
        Descent::Over
    }
}

style!(
    VecOutParams,
    Ungated,
    "a &mut Vec parameter lets any caller push without the checks; give the collection a type that owns its rules"
);
