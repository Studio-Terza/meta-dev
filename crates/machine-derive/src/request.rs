use expand::Expansion;
use proc_macro2::{Ident, TokenStream};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Data, DeriveInput, Error, Expr, Token, Type, parenthesized};

#[derive(Debug)]
pub struct Request;

enum Setting {
    Program(Expr),
    Words(Vec<Expr>),
    Fed(Expr),
    Inherited,
    Timeout(Expr),
    Answer(Answering),
    Failed,
}

enum Answering {
    Ran,
    Json(Type),
    Heard(Type),
    Listed(Type),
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
    const UNWORDED: &'static str = "a request spells its words: #[request(words(...))]";
    const UNTIMED: &'static str = "a request names its timeout in seconds: #[request(timeout = ...)]";
    const UNPLACED: &'static str = "a request is a struct with named fields, and runs in its `directory` field";
    const UNKNOWN: &'static str = "a request setting is program, words, fed, inherited, timeout, answer or failed";

    fn inside<Held>(
        input: ParseStream<'_>,
        parsed: impl FnOnce(ParseStream<'_>) -> syn::Result<Held>,
    ) -> syn::Result<Held> {
        let inside;
        parenthesized!(inside in input);
        parsed(&inside)
    }
}

impl Answering {
    fn answered(&self, failed: Option<&TokenStream>) -> Answered {
        let printed = quote! {
            match ran {
                ::core::result::Result::Ok(::dispatch_ports::Ran::Succeeded(printed) #failed) => ::core::result::Result::Ok(printed),
                _ => ::core::result::Result::Err(::dispatch_ports::Unanswered::Unrun),
            }?
        };
        match self {
            Answering::Ran => Answered {
                answer: quote!(::core::option::Option<::dispatch_ports::Ran>),
                read: quote! {
                    match ran {
                        ::core::result::Result::Ok(ran) => ::core::option::Option::Some(ran),
                        ::core::result::Result::Err(_) => ::core::option::Option::None,
                    }
                },
            },
            Answering::Json(read) => Answered {
                answer: quote!(::core::result::Result<#read, ::dispatch_ports::Unanswered<::json_ports::JsonFailure>>),
                read: quote! {
                    #printed.decoded::<::json_ports::Json, #read>().map_err(::dispatch_ports::Unanswered::Unheard)
                },
            },
            Answering::Heard(read) => Answered {
                answer: quote! {
                    ::core::result::Result<
                        #read,
                        ::dispatch_ports::Unanswered<<#read as ::core::str::FromStr>::Err>,
                    >
                },
                read: quote!(#printed.parsed::<#read>().map_err(::dispatch_ports::Unanswered::Unheard)),
            },
            Answering::Listed(read) => Answered {
                answer: quote! {
                    ::core::result::Result<
                        ::std::vec::Vec<<#read as ::json_ports::Listing>::Item>,
                        ::dispatch_ports::Unanswered<<#read as ::json_ports::Listing>::Unread>,
                    >
                },
                read: quote!(#printed.listed::<#read>().map_err(::dispatch_ports::Unanswered::Unheard)),
            },
        }
    }
}

impl Parse for Setting {
    fn parse(input: ParseStream<'_>) -> syn::Result<Setting> {
        let name: Ident = input.parse()?;
        let named = || input.parse::<Token![=]>();
        match name.to_string().as_str() {
            Request::PROGRAM => named().and_then(|_| input.parse()).map(Setting::Program),
            Request::WORDS => Request::inside(input, Punctuated::<Expr, Token![,]>::parse_terminated)
                .map(|words| Setting::Words(words.into_iter().collect())),
            Request::FED => named().and_then(|_| input.parse()).map(Setting::Fed),
            Request::INHERITED => Ok(Setting::Inherited),
            Request::TIMEOUT => named().and_then(|_| input.parse()).map(Setting::Timeout),
            Request::ANSWER => named().and_then(|_| input.parse()).map(Setting::Answer),
            Request::FAILED => Ok(Setting::Failed),
            _ => Err(Error::new_spanned(name, Request::UNKNOWN)),
        }
    }
}

impl Parse for Answering {
    fn parse(input: ParseStream<'_>) -> syn::Result<Answering> {
        let kind: Ident = input.parse()?;
        match kind.to_string().as_str() {
            Request::RAN => Ok(Answering::Ran),
            Request::JSON => Request::inside(input, Type::parse).map(Answering::Json),
            Request::HEARD => Request::inside(input, Type::parse).map(Answering::Heard),
            Request::LISTED => Request::inside(input, Type::parse).map(Answering::Listed),
            _ => Err(Error::new_spanned(kind, Request::UNANSWERED)),
        }
    }
}

impl Expansion for Request {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let name = &input.ident;
        let refused = |lacking: &str| Error::new_spanned(name, lacking);
        let named: Vec<&Ident> = match &input.data {
            Data::Struct(shape) => shape.fields.iter().filter_map(|field| field.ident.as_ref()).collect(),
            Data::Enum(_) | Data::Union(_) => Vec::new(),
        };
        let placed = named.iter().find(|field| **field == Request::DIRECTORY);
        let directory = placed.ok_or_else(|| refused(Request::UNPLACED))?;
        let marked = input.attrs.iter().find(|attribute| attribute.path().is_ident(Request::ATTRIBUTE));
        let settings = marked
            .ok_or_else(|| refused(Request::UNPROGRAMMED))?
            .parse_args_with(Punctuated::<Setting, Token![,]>::parse_terminated)?;
        let program = settings.iter().find_map(|setting| match setting {
            Setting::Program(program) => Some(program),
            _ => None,
        });
        let words = settings.iter().find_map(|setting| match setting {
            Setting::Words(words) => Some(words),
            _ => None,
        });
        let timeout = settings.iter().find_map(|setting| match setting {
            Setting::Timeout(timeout) => Some(timeout),
            _ => None,
        });
        let answering = settings.iter().find_map(|setting| match setting {
            Setting::Answer(answering) => Some(answering),
            _ => None,
        });
        let failed = settings.iter().find_map(|setting| match setting {
            Setting::Failed => Some(quote!(| ::dispatch_ports::Ran::Failed(printed, _))),
            _ => None,
        });
        let handed = settings.iter().filter_map(|setting| match setting {
            Setting::Fed(said) => Some(quote!(.fed(::std::string::ToString::to_string(&(#said))))),
            Setting::Inherited => Some(quote!(.printing(::dispatch_ports::Output::Inherited))),
            _ => None,
        });
        let called = program.ok_or_else(|| refused(Request::UNPROGRAMMED))?;
        let spelled = words.ok_or_else(|| refused(Request::UNWORDED))?;
        let timed = timeout.ok_or_else(|| refused(Request::UNTIMED))?;
        let answered = answering.ok_or_else(|| refused(Request::UNANSWERED))?.answered(failed.as_ref());
        let Answered { answer, read } = answered;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::machine::Called for #name #arguments #bounds {
                type Answer = #answer;

                fn call(&self) -> ::dispatch_ports::Call {
                    let Self { #(#named),* } = self;
                    #(let _ = #named;)*
                    let words = vec![#(::std::string::ToString::to_string(&(#spelled))),*];
                    let timeout = ::timer_ports::Timeout::from(#timed);
                    ::dispatch_ports::Call::new(#called, words, ::core::clone::Clone::clone(#directory), timeout)
                        #(#handed)*
                }

                fn read(
                    ran: ::core::result::Result<::dispatch_ports::Ran, ::machine::Refusal>,
                    _: ::timer_ports::Wall,
                    _: ::timer_ports::Wall,
                ) -> Self::Answer {
                    #read
                }
            }
        })
    }
}
