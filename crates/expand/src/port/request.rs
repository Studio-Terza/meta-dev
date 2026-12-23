use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Error, Expr, parenthesized};

use crate::expansion::Expansion;
use crate::item::{Branch, Fields, Item, Shape};
use crate::marks::{Listed, Marker, Settings};
use crate::named::Named;
use crate::refused::Refused;
use crate::typed::Typed;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Request;

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
enum Setting {
    Program,
    Words,
    Fed,
    Detached,
    Inherited,
    Timeout,
    Answer,
    Failed,
}

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
enum Answer {
    Ran,
    Json,
    Heard,
}

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
enum Placing {
    Directory,
}

#[derive(Debug)]
enum Answering {
    Ran,
    Json(Typed),
    Heard(Typed),
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("a request names its program: #[request(program = ...)]")]
    Unprogrammed,
    #[error("a request names its answer: #[request(answer = ran | json(Type) | heard(Type))]")]
    Unanswered,
    #[error("a request spells its words: #[request(words(...))], on the type or on each variant")]
    Unworded,
    #[error(
        "a request names its timeout in seconds: #[request(timeout = ...)], on the type or on each variant, unless it is detached"
    )]
    Untimed,
    #[error("a detached request starts with nothing on standard input: drop fed or detached")]
    Overfed,
    #[error("a request runs in its `directory` field")]
    Unplaced,
    #[error("a request's fields are named")]
    Unnamed,
}

impl Parse for Answering {
    fn parse(input: ParseStream<'_>) -> Result<Answering, Error> {
        let kind: Named = input.parse()?;
        let read = || {
            let inside;
            parenthesized!(inside in input);
            inside.parse::<Typed>()
        };
        match kind.among() {
            Some(Answer::Ran) => Ok(Answering::Ran),
            Some(Answer::Json) => read().map(Answering::Json),
            Some(Answer::Heard) => read().map(Answering::Heard),
            None => Err(Refused::at(&kind, Refusal::Unanswered).into()),
        }
    }
}

impl Settings<Setting> {
    fn spoken(&self, branch: &Branch) -> Result<Written, Refused> {
        let name = &branch.name;
        let Fields::Named(fields) = &branch.fields else { return Err(Refused::at(name, Refusal::Unnamed)) };
        let named: Vec<&Named> = fields.iter().map(|field| &field.name).collect();
        let program: Expr = self.valued(Setting::Program)?.ok_or_else(|| Refused::at(name, Refusal::Unprogrammed))?;
        let spelled: Option<Listed<Expr>> = self.valued(Setting::Words)?;
        let words: Vec<Expr> = spelled.into_iter().flatten().collect();
        words.first().ok_or_else(|| Refused::at(name, Refusal::Unworded))?;
        let detached = self.said(Setting::Detached);
        let timeout = match (self.valued::<Expr>(Setting::Timeout)?, detached) {
            (Some(said), _) => {
                let called = Written::from(quote!(#said)).read::<Named>().into_iter().next();
                called.filter(|field| named.contains(&field)).map_or_else(
                    || quote!(::timer_ports::Timeout::new(#said)),
                    |held| quote!(::core::clone::Clone::clone(#held)),
                )
            }
            (None, Some(_)) => quote!(<::timer_ports::Timeout as ::core::default::Default>::default()),
            (None, None) => return Err(Refused::at(name, Refusal::Untimed)),
        };
        named
            .iter()
            .find(|field| field.among() == Some(Placing::Directory))
            .ok_or_else(|| Refused::at(name, Refusal::Unplaced))?;
        let fed = self.valued::<Expr>(Setting::Fed)?.map(|said| quote!(.fed(::file_ports::Text::told(&(#said)))));
        let printing = match (&fed, detached, self.said(Setting::Inherited)) {
            (Some(said), Some(_), _) => return Err(Refused::at(said, Refusal::Overfed)),
            (None, Some(_), _) => quote!(.printing(::dispatch_ports::Output::Detached)),
            (_, None, Some(_)) => quote!(.printing(::dispatch_ports::Output::Inherited)),
            (_, None, None) => quote!(),
        };
        let spoken = quote! {
            { #(#named,)* .. } => {
                #(let _ = #named;)*
                let program = ::file_ports::Text::told(&(#program));
                let words = vec![#(::file_ports::Text::told(&(#words))),*];
                let timeout = #timeout;
                ::dispatch_ports::Call::new(program, words,::core::clone::Clone::clone(directory), timeout)#fed #printing
            }
        };
        Ok(spoken.into())
    }
}

impl Expansion for Request {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { name, own, marks, generic, shape, .. } = item;
        let whole: Settings<Setting> = marks.read(Marker::Request)?;
        let answering: Answering =
            whole.valued(Setting::Answer)?.ok_or_else(|| Refused::at(&name, Refusal::Unanswered))?;
        let printed = whole.said(Setting::Failed).map_or_else(
            || quote!(ran.and_then(::dispatch_ports::Ran::succeeded)),
            |_failed| {
                quote! {
                    match ran {
                        ::core::option::Option::Some(
                            ::dispatch_ports::Ran::Succeeded(printed) | ::dispatch_ports::Ran::Failed(printed, _),
                        ) => ::core::option::Option::Some(printed),
                        ::core::option::Option::Some(::dispatch_ports::Ran::Overdue) | ::core::option::Option::None => {
                            ::core::option::Option::None
                        }
                    }
                }
            },
        );
        let unrun = quote!(#printed.ok_or(::dispatch_ports::Unanswered::Unrun)?);
        let (answer, read) = match answering {
            Answering::Ran => (
                quote!(::core::option::Option<::dispatch_ports::Ran>),
                quote!(::core::option::Option::<&::dispatch_ports::Ran>::cloned(ran)),
            ),
            Answering::Json(read) => (
                quote!(::core::result::Result<#read, ::dispatch_ports::Unanswered<::json_ports::JsonFailure>>),
                quote!(::json_ports::Json::read(#unrun).map_err(::dispatch_ports::Unanswered::Unheard)),
            ),
            Answering::Heard(read) => (
                quote! {
                    ::core::result::Result<
                        #read,
                        ::dispatch_ports::Unanswered<<#read as ::json_ports::Grammar>::Unread>,
                    >
                },
                quote! {
                    <#read as ::json_ports::Grammar>::parsed(#unrun)
                        .map_err(::dispatch_ports::Unanswered::Unheard)
                },
            ),
        };
        let arms = match shape {
            Shape::Struct(fields) => whole.spoken(&Branch { name, marks, fields }).map(|spoken| quote!(Self #spoken)),
            Shape::Enum(branches) => branches
                .iter()
                .map(|branch| {
                    let nested: Settings<Setting> = branch.marks.read(Marker::Request)?;
                    let settings: Settings<Setting> = [whole.clone(), nested].into_iter().collect();
                    let called = &branch.name;
                    settings.spoken(branch).map(|spoken| quote!(Self::#called #spoken))
                })
                .collect(),
            Shape::Union(_) => Err(Refused::at(&name, Refusal::Unnamed)),
        }?;
        let body = quote! {
            type Answer = #answer;

            fn asked(&self, _: ::timer_ports::Wall) -> ::machine::Asked {
                ::machine::Asked::Ran(vec![match self { #arms }])
            }

            fn heard(&self, answered: &::machine::Answered, _: ::timer_ports::Wall) -> Self::Answer {
                let ran = answered.ran();
                #read
            }
        };
        Ok(generic.implemented(&quote!(::machine::Request for #own), &body))
    }
}
