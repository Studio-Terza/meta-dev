use proc_macro2::{Ident, TokenStream};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Attribute, Data, DeriveInput, Error, Expr, Fields, Token, Type, parenthesized};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Request;

#[derive(Default)]
struct Requested {
    program: Option<Expr>,
    words: Vec<Expr>,
    fed: Option<Expr>,
    lifetime: Lifetime,
    timeout: Option<Expr>,
    answer: Option<Answering>,
    reading: Reading,
}

#[derive(Clone, Copy, Default)]
enum Lifetime {
    #[default]
    Awaited,
    Inherited,
    Detached,
}

struct Spoken<'input> {
    program: &'input Expr,
    words: &'input [Expr],
    fed: Option<&'input Expr>,
    lifetime: Lifetime,
    timeout: Option<&'input Expr>,
}

struct Asking(Requested);

enum Answering {
    Ran,
    Json(Type),
    Heard(Type),
    Listed(Type),
}

#[derive(Clone, Copy, Default)]
enum Reading {
    #[default]
    Succeeded,
    Printed,
}

struct Answered {
    answer: TokenStream,
    read: TokenStream,
}

impl Request {
    const ATTRIBUTE: &'static str = "request";
    const PROGRAM: &'static str = "program";
    const WORDS: &'static str = "words";
    const FED: &'static str = "fed";
    const DETACHED: &'static str = "detached";
    const INHERITED: &'static str = "inherited";
    const TIMEOUT: &'static str = "timeout";
    const ANSWER: &'static str = "answer";
    const FAILED: &'static str = "failed";
    const RAN: &'static str = "ran";
    const JSON: &'static str = "json";
    const HEARD: &'static str = "heard";
    const LISTED: &'static str = "listed";
    const DIRECTORY: &'static str = "directory";
    const UNPROGRAMMED: &'static str = "a request names its program: #[request(program = ...)]";
    const UNANSWERED: &'static str =
        "a request names its answer: #[request(answer = ran | json(Type) | heard(Type) | listed(Type))]";
    const UNWORDED: &'static str = "a request spells its words: #[request(words(...))], on the type or on each variant";
    const UNTIMED: &'static str = "a request names its timeout in seconds: #[request(timeout = ...)], on the type or on \
                                   each variant, unless it is detached";
    const OVERFED: &'static str = "a detached request starts with nothing on standard input: drop fed or detached";
    const UNPLACED: &'static str = "a request runs in its `directory` field";
    const UNNAMED: &'static str = "a request's fields are named";
    const UNKNOWN: &'static str =
        "a request setting is program, words, fed, detached, inherited, timeout, answer or failed";

    fn requested(attributes: &[Attribute]) -> syn::Result<Requested> {
        let asked = attributes
            .iter()
            .filter(|attribute| attribute.path().is_ident(Request::ATTRIBUTE))
            .map(Attribute::parse_args::<Requested>)
            .collect::<syn::Result<Vec<Requested>>>()?;
        Ok(asked.into_iter().reduce(Requested::joined).unwrap_or_default())
    }

    fn named(fields: &Fields) -> syn::Result<Vec<&Ident>> {
        match fields {
            Fields::Named(named) => Ok(named.named.iter().filter_map(|field| field.ident.as_ref()).collect()),
            Fields::Unit => Ok(Vec::new()),
            Fields::Unnamed(unnamed) => Err(Error::new_spanned(unnamed, Request::UNNAMED)),
        }
    }

    fn spoken(spoken: &Spoken<'_>, fields: &Fields, shape: &TokenStream) -> syn::Result<TokenStream> {
        let Spoken { program, words, fed, lifetime, timeout: timed } = spoken;
        words.first().ok_or_else(|| Error::new_spanned(program, Request::UNWORDED))?;
        let timeout = match (timed, lifetime) {
            (Some(seconds), _) => quote!(#seconds),
            (None, Lifetime::Detached) => quote!(0),
            (None, Lifetime::Awaited | Lifetime::Inherited) => {
                return Err(Error::new_spanned(program, Request::UNTIMED));
            }
        };
        let named = Request::named(fields)?;
        named
            .iter()
            .find(|name| **name == Request::DIRECTORY)
            .ok_or_else(|| Error::new_spanned(fields, Request::UNPLACED))?;
        let handed = |said: &Expr| quote!(.fed(::std::string::ToString::to_string(&(#said))));
        let shown = quote!(.printing(::dispatch_ports::Output::Inherited));
        let feeding = match (fed, lifetime) {
            (Some(said), Lifetime::Awaited) => handed(said),
            (Some(said), Lifetime::Inherited) => {
                let handing = handed(said);
                quote!(#handing #shown)
            }
            (None, Lifetime::Inherited) => shown,
            (None, Lifetime::Detached) => quote!(.printing(::dispatch_ports::Output::Detached)),
            (None, Lifetime::Awaited) => TokenStream::new(),
            (Some(said), Lifetime::Detached) => return Err(Error::new_spanned(said, Request::OVERFED)),
        };
        Ok(quote! {
            #shape { #(#named,)* .. } => {
                #(let _ = #named;)*
                let words = vec![#(::std::string::ToString::to_string(&(#words))),*];
                let timeout = <::timer_ports::Timeout as ::newtype::Newtype>::new(#timeout);
                ::dispatch_ports::Call::new(#program, words, ::core::clone::Clone::clone(directory), timeout)#feeding
            }
        })
    }
}

impl Answering {
    fn answered(&self, reading: Reading) -> Answered {
        let printed = match reading {
            Reading::Succeeded => quote! {
                match ran {
                    ::core::option::Option::Some(::dispatch_ports::Ran::Succeeded(printed)) => {
                        ::core::option::Option::Some(printed)
                    }
                    ::core::option::Option::Some(
                        ::dispatch_ports::Ran::Failed(..) | ::dispatch_ports::Ran::Overdue,
                    )
                    | ::core::option::Option::None => ::core::option::Option::None,
                }
            },
            Reading::Printed => quote! {
                match ran {
                    ::core::option::Option::Some(
                        ::dispatch_ports::Ran::Succeeded(printed) | ::dispatch_ports::Ran::Failed(printed, _),
                    ) => ::core::option::Option::Some(printed),
                    ::core::option::Option::Some(::dispatch_ports::Ran::Overdue) | ::core::option::Option::None => {
                        ::core::option::Option::None
                    }
                }
            },
        };
        let unrun = quote!(#printed.ok_or(::dispatch_ports::Unanswered::Unrun)?);
        match self {
            Answering::Ran => Answered {
                answer: quote!(::core::option::Option<::dispatch_ports::Ran>),
                read: quote!(::core::option::Option::<&::dispatch_ports::Ran>::cloned(ran)),
            },
            Answering::Json(read) => Answered {
                answer: quote!(::core::result::Result<#read, ::dispatch_ports::Unanswered<::json_ports::JsonFailure>>),
                read: quote!(::json_ports::Json::read(#unrun.read()).map_err(::dispatch_ports::Unanswered::Unheard)),
            },
            Answering::Heard(read) => Answered {
                answer: quote! {
                    ::core::result::Result<
                        #read,
                        ::dispatch_ports::Unanswered<<#read as ::json_ports::Grammar>::Unread>,
                    >
                },
                read: quote! {
                    <#read as ::json_ports::Grammar>::parsed(#unrun.read())
                        .map_err(::dispatch_ports::Unanswered::Unheard)
                },
            },
            Answering::Listed(read) => Answered {
                answer: quote! {
                    ::core::result::Result<
                        ::std::vec::Vec<<#read as ::json_ports::Listing>::Item>,
                        ::dispatch_ports::Unanswered<<#read as ::json_ports::Listing>::Unread>,
                    >
                },
                read: quote! {
                    <#read as ::json_ports::Listing>::listed(#unrun.read())
                        .map_err(::dispatch_ports::Unanswered::Unheard)
                },
            },
        }
    }
}

impl Lifetime {
    fn joined(self, other: Lifetime) -> Lifetime {
        match (self, other) {
            (Lifetime::Detached, _) | (_, Lifetime::Detached) => Lifetime::Detached,
            (Lifetime::Inherited, _) | (_, Lifetime::Inherited) => Lifetime::Inherited,
            (Lifetime::Awaited, Lifetime::Awaited) => Lifetime::Awaited,
        }
    }
}

impl Requested {
    fn joined(self, later: Requested) -> Requested {
        Requested {
            program: later.program.or(self.program),
            words: if later.words.is_empty() { self.words } else { later.words },
            fed: later.fed.or(self.fed),
            lifetime: later.lifetime.joined(self.lifetime),
            timeout: later.timeout.or(self.timeout),
            answer: later.answer.or(self.answer),
            reading: match (self.reading, later.reading) {
                (Reading::Printed, _) | (_, Reading::Printed) => Reading::Printed,
                (Reading::Succeeded, Reading::Succeeded) => Reading::Succeeded,
            },
        }
    }
}

impl Parse for Requested {
    fn parse(input: ParseStream<'_>) -> syn::Result<Requested> {
        let settings = Punctuated::<Asking, Token![,]>::parse_terminated(input)?;
        let asked = settings.into_iter().map(|Asking(setting)| setting);
        Ok(asked.reduce(Requested::joined).unwrap_or_default())
    }
}

impl Parse for Asking {
    fn parse(input: ParseStream<'_>) -> syn::Result<Asking> {
        let name: Ident = input.parse()?;
        let spelled = name.to_string();
        let setting = if spelled == Request::PROGRAM {
            input.parse::<Token![=]>()?;
            Ok(Requested { program: Some(input.parse()?), ..Requested::default() })
        } else if spelled == Request::FED {
            input.parse::<Token![=]>()?;
            Ok(Requested { fed: Some(input.parse()?), ..Requested::default() })
        } else if spelled == Request::DETACHED {
            Ok(Requested { lifetime: Lifetime::Detached, ..Requested::default() })
        } else if spelled == Request::INHERITED {
            Ok(Requested { lifetime: Lifetime::Inherited, ..Requested::default() })
        } else if spelled == Request::TIMEOUT {
            input.parse::<Token![=]>()?;
            Ok(Requested { timeout: Some(input.parse()?), ..Requested::default() })
        } else if spelled == Request::FAILED {
            Ok(Requested { reading: Reading::Printed, ..Requested::default() })
        } else if spelled == Request::WORDS {
            let inside;
            parenthesized!(inside in input);
            let words = Punctuated::<Expr, Token![,]>::parse_terminated(&inside)?;
            Ok(Requested { words: words.into_iter().collect(), ..Requested::default() })
        } else if spelled == Request::ANSWER {
            input.parse::<Token![=]>()?;
            Ok(Requested { answer: Some(input.parse()?), ..Requested::default() })
        } else {
            Err(Error::new_spanned(name, Request::UNKNOWN))
        };
        setting.map(Asking)
    }
}

impl Parse for Answering {
    fn parse(input: ParseStream<'_>) -> syn::Result<Answering> {
        let kind: Ident = input.parse()?;
        let spelled = kind.to_string();
        let read = || -> syn::Result<Type> {
            let inside;
            parenthesized!(inside in input);
            inside.parse()
        };
        if spelled == Request::RAN {
            Ok(Answering::Ran)
        } else if spelled == Request::JSON {
            Ok(Answering::Json(read()?))
        } else if spelled == Request::HEARD {
            Ok(Answering::Heard(read()?))
        } else if spelled == Request::LISTED {
            Ok(Answering::Listed(read()?))
        } else {
            Err(Error::new_spanned(kind, Request::UNANSWERED))
        }
    }
}

impl Expansion for Input<Request> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input: DeriveInput = self.into_inner();
        let name = &input.ident;
        let requested = Request::requested(&input.attrs)?;
        let program = requested.program.as_ref().ok_or_else(|| Error::new_spanned(name, Request::UNPROGRAMMED))?;
        let answering = requested.answer.as_ref().ok_or_else(|| Error::new_spanned(name, Request::UNANSWERED))?;
        let Answered { answer, read } = answering.answered(requested.reading);
        let arms = match &input.data {
            Data::Struct(shape) => {
                let spoken = Spoken {
                    program,
                    words: &requested.words,
                    fed: requested.fed.as_ref(),
                    lifetime: requested.lifetime,
                    timeout: requested.timeout.as_ref(),
                };
                vec![Request::spoken(&spoken, &shape.fields, &quote!(Self))?]
            }
            Data::Enum(shape) => shape
                .variants
                .iter()
                .map(|variant| {
                    let own = Request::requested(&variant.attrs)?;
                    let spoken = Spoken {
                        program,
                        words: &own.words,
                        fed: own.fed.as_ref().or(requested.fed.as_ref()),
                        lifetime: own.lifetime.joined(requested.lifetime),
                        timeout: own.timeout.as_ref().or(requested.timeout.as_ref()),
                    };
                    let ident = &variant.ident;
                    Request::spoken(&spoken, &variant.fields, &quote!(Self::#ident))
                })
                .collect::<syn::Result<Vec<TokenStream>>>()?,
            Data::Union(shape) => return Err(Error::new_spanned(shape.union_token, Request::UNNAMED)),
        };
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::machine::Request for #name #arguments #bounds {
                type Answer = #answer;

                fn asked(&self, _: ::timer_ports::Wall) -> ::std::vec::Vec<::machine::Asked> {
                    ::std::vec![::machine::Asked::Ran(::std::vec![match self { #(#arms)* }])]
                }

                fn heard(&self, answered: &[::machine::Answered], _: ::timer_ports::Wall) -> Self::Answer {
                    let ran = match answered {
                        [::machine::Answered::Ran(_, each), ..] => match each.first() {
                            ::core::option::Option::Some(::core::result::Result::Ok(ran)) => {
                                ::core::option::Option::Some(ran)
                            }
                            _ => ::core::option::Option::None,
                        },
                        _ => ::core::option::Option::None,
                    };
                    #read
                }
            }
        })
    }
}
