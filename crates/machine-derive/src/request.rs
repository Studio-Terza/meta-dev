use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Error, Expr, Generics, Ident, ItemStruct, Token, Type, parenthesized};

mod keyword {
    syn::custom_keyword!(program);
    syn::custom_keyword!(words);
    syn::custom_keyword!(fed);
    syn::custom_keyword!(inherited);
    syn::custom_keyword!(timeout);
    syn::custom_keyword!(answer);
    syn::custom_keyword!(failed);
    syn::custom_keyword!(ran);
    syn::custom_keyword!(heard);
    syn::custom_keyword!(listed);
}

#[derive(Debug)]
pub struct Request {
    ident: Ident,
    generics: Generics,
    fields: Vec<Ident>,
    directory: Ident,
    settings: Settings,
}

#[derive(Debug)]
struct Settings {
    program: Expr,
    words: Vec<Expr>,
    fed: Option<Expr>,
    inherited: Option<keyword::inherited>,
    timeout: Expr,
    answer: Answer,
    failed: Option<keyword::failed>,
}

#[derive(Debug)]
enum Answer {
    Ran,
    Heard(Type),
    Listed(Type),
}

impl Request {
    const ATTRIBUTE: &'static str = "request";
    const DIRECTORY: &'static str = "directory";
    const UNMARKED: &'static str =
        "a request names its call: #[request(program = ..., words(...), timeout = ..., answer = ...)]";
    const UNPLACED: &'static str = "a request is a struct with named fields, and runs in its `directory` field";
}

impl Settings {
    fn named<Keyword: Parse, Held: Parse>(input: ParseStream<'_>) -> syn::Result<Held> {
        input.parse::<Keyword>()?;
        input.parse::<Token![=]>()?;
        let held = input.parse()?;
        input.parse::<Token![,]>()?;
        Ok(held)
    }
}

impl Answer {
    fn typed<Keyword: Parse>(input: ParseStream<'_>) -> syn::Result<Type> {
        input.parse::<Keyword>()?;
        let inside;
        parenthesized!(inside in input);
        inside.parse()
    }
}

impl Parse for Request {
    fn parse(input: ParseStream<'_>) -> syn::Result<Request> {
        let ItemStruct { attrs, ident, generics, fields, .. } = input.parse()?;
        let marked = attrs.iter().find(|attribute| attribute.path().is_ident(Request::ATTRIBUTE));
        let settings = marked.ok_or_else(|| Error::new_spanned(&ident, Request::UNMARKED))?.parse_args()?;
        let named: Vec<Ident> = fields.into_iter().filter_map(|field| field.ident).collect();
        let placed = named.iter().find(|field| *field == Request::DIRECTORY).cloned();
        let directory = placed.ok_or_else(|| Error::new_spanned(&ident, Request::UNPLACED))?;
        Ok(Request { ident, generics, fields: named, directory, settings })
    }
}

impl Parse for Settings {
    fn parse(input: ParseStream<'_>) -> syn::Result<Settings> {
        let program = Settings::named::<keyword::program, Expr>(input)?;
        input.parse::<keyword::words>()?;
        let inside;
        parenthesized!(inside in input);
        let words = Punctuated::<Expr, Token![,]>::parse_terminated(&inside)?.into_iter().collect();
        input.parse::<Token![,]>()?;
        let feeding = input.peek(keyword::fed).then(|| Settings::named::<keyword::fed, Expr>(input));
        let fed = feeding.transpose()?;
        let inherited = input.parse::<Option<keyword::inherited>>()?;
        inherited.map(|_| input.parse::<Token![,]>()).transpose()?;
        let timeout = Settings::named::<keyword::timeout, Expr>(input)?;
        input.parse::<keyword::answer>()?;
        input.parse::<Token![=]>()?;
        let answer = input.parse()?;
        input.parse::<Option<Token![,]>>()?;
        let failed = input.parse()?;
        input.parse::<Option<Token![,]>>()?;
        Ok(Settings { program, words, fed, inherited, timeout, answer, failed })
    }
}

impl Parse for Answer {
    fn parse(input: ParseStream<'_>) -> syn::Result<Answer> {
        let look = input.lookahead1();
        if look.peek(keyword::ran) {
            input.parse::<keyword::ran>().map(|_| Answer::Ran)
        } else if look.peek(keyword::heard) {
            Answer::typed::<keyword::heard>(input).map(Answer::Heard)
        } else if look.peek(keyword::listed) {
            Answer::typed::<keyword::listed>(input).map(Answer::Listed)
        } else {
            Err(look.error())
        }
    }
}

impl ToTokens for Request {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Request { ident, generics, fields, directory, settings } = self;
        let Settings { program, words, fed, inherited, timeout, answer, failed } = settings;
        let feeding = fed.iter();
        let printing = inherited.map(|_| quote!(.printing(::dispatch_ports::Output::Inherited)));
        let failing = failed.map(|_| quote!(| ::dispatch_ports::Ran::Failed(printed, _)));
        let printed = quote! {
            match ran {
                ::core::result::Result::Ok(::dispatch_ports::Ran::Succeeded(printed) #failing) => ::core::result::Result::Ok(printed),
                _ => ::core::result::Result::Err(::dispatch_ports::Unanswered::Unrun),
            }?
        };
        let (answered, read) = match answer {
            Answer::Ran => (
                quote!(::core::option::Option<::dispatch_ports::Ran>),
                quote! {
                    match ran {
                        ::core::result::Result::Ok(ran) => ::core::option::Option::Some(ran),
                        ::core::result::Result::Err(_) => ::core::option::Option::None,
                    }
                },
            ),
            Answer::Heard(held) => (
                quote! {
                    ::core::result::Result<
                        #held,
                        ::dispatch_ports::Unanswered<<#held as ::core::str::FromStr>::Err>,
                    >
                },
                quote!(#printed.parsed::<#held>().map_err(::dispatch_ports::Unanswered::Unheard)),
            ),
            Answer::Listed(held) => (
                quote! {
                    ::core::result::Result<
                        ::std::vec::Vec<<#held as ::json_ports::Listing>::Item>,
                        ::dispatch_ports::Unanswered<<#held as ::json_ports::Listing>::Unread>,
                    >
                },
                quote!(#printed.listed::<#held>().map_err(::dispatch_ports::Unanswered::Unheard)),
            ),
        };
        let (implemented, arguments, bounds) = generics.split_for_impl();
        quote! {
            impl #implemented ::machine::Called for #ident #arguments #bounds {
                type Answer = #answered;

                fn call(&self) -> ::dispatch_ports::Call {
                    let Self { #(#fields),* } = self;
                    #(let _ = #fields;)*
                    let words = vec![#(::std::string::ToString::to_string(&(#words))),*];
                    let timeout = ::timer_ports::Timeout::from(#timeout);
                    ::dispatch_ports::Call::new(#program, words, ::core::clone::Clone::clone(#directory), timeout)
                        #(.fed(::std::string::ToString::to_string(&(#feeding))))*
                        #printing
                }

                fn read(
                    ran: ::core::result::Result<::dispatch_ports::Ran, ::machine::Refusal>,
                    _: ::timer_ports::Wall,
                    _: ::timer_ports::Wall,
                ) -> Self::Answer {
                    #read
                }
            }
        }
        .to_tokens(tokens);
    }
}
