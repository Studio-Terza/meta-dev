use proc_macro2::{Ident, Span, TokenStream};
use quote::{ToTokens, format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{Error, FnArg, Generics, ImplItem, ImplItemFn, ItemImpl, Pat, PatType, ReturnType, Token, Type, Visibility};

#[derive(Debug)]
pub struct Step;

#[derive(Debug)]
struct Asked {
    field: Ident,
    request: Type,
}

#[derive(Debug)]
struct Owner {
    host: Type,
    generics: Generics,
}

impl Owner {
    fn merged(&self, own: &Generics) -> Generics {
        let mut generics = self.generics.clone();
        generics.params.extend(own.params.iter().cloned());
        let predicates = own.where_clause.iter().flat_map(|clause| clause.predicates.iter().cloned());
        generics.make_where_clause().predicates.extend(predicates);
        generics
    }
}

#[derive(Debug)]
struct Held {
    field: Ident,
    owned: Type,
    argument: TokenStream,
}

#[derive(Debug)]
struct Round<'step> {
    name: Ident,
    visibility: &'step Visibility,
    asked: &'step [Asked],
}

impl Step {
    const ASKS: &'static str = "asks";
    const UNASKED: &'static str = "a step names the requests its state asks: #[asks(field: Request, ...)]";
    const UNHEARD: &'static str = "a step takes its state's fields, each `name: Type`, then one answer per request";
    const UNENDED: &'static str = "a step returns the state it goes to next";
    const UNHOSTED: &'static str = "#[steps] goes on an impl block whose #[asks(..)] functions are steps";

    #[must_use]
    pub fn expanded(attributes: TokenStream, item: TokenStream) -> TokenStream {
        let hosted = syn::parse2::<syn::parse::Nothing>(attributes).and_then(|_nothing| syn::parse2::<ItemImpl>(item));
        match hosted.map_err(|error| Error::new(error.span(), Step::UNHOSTED)).and_then(Step::hosted) {
            Ok(expansion) => expansion,
            Err(error) => error.to_compile_error(),
        }
    }

    fn hosted(mut host: ItemImpl) -> syn::Result<TokenStream> {
        let owner = Owner { host: host.self_ty.as_ref().clone(), generics: host.generics.clone() };
        let states = host
            .items
            .iter_mut()
            .filter_map(|item| match item {
                ImplItem::Fn(step) => {
                    let at = step.attrs.iter().position(|attribute| attribute.path().is_ident(Step::ASKS))?;
                    let marked = step.attrs.remove(at);
                    let parsed = marked.parse_args_with(Punctuated::<Asked, Token![,]>::parse_terminated);
                    Some(parsed.and_then(|asked| Step::state(&owner, &asked.into_iter().collect::<Vec<_>>(), step)))
                }
                _ => None,
            })
            .collect::<syn::Result<Vec<TokenStream>>>()?;
        Ok(quote!(#(#states)* #host))
    }

    fn named(param: &FnArg) -> syn::Result<Held> {
        let FnArg::Typed(PatType { pat, ty, .. }) = param else { return Err(Error::new_spanned(param, Step::UNHEARD)) };
        let Pat::Ident(named) = pat.as_ref() else { return Err(Error::new_spanned(pat, Step::UNHEARD)) };
        let field = named.ident.clone();
        Ok(match ty.as_ref() {
            Type::Reference(lent) if lent.lifetime.is_none() => {
                let owned = match lent.elem.as_ref() {
                    Type::Slice(slice) => {
                        let element = &slice.elem;
                        syn::parse_quote!(::std::vec::Vec<#element>)
                    }
                    elem => elem.clone(),
                };
                Held { argument: quote!(&#field), field, owned }
            }
            owned => Held { argument: field.to_token_stream(), field, owned: owned.clone() },
        })
    }

    fn state(owner: &Owner, asked: &[Asked], step: &ImplItemFn) -> syn::Result<TokenStream> {
        let inputs: Vec<&FnArg> = step.sig.inputs.iter().collect();
        let kept = inputs.len().checked_sub(asked.len()).filter(|_kept| !asked.is_empty());
        let fields =
            inputs.get(..kept.ok_or_else(|| Error::new_spanned(&step.sig, Step::UNHEARD))?).unwrap_or_default();
        let held = fields.iter().map(|param| Step::named(param)).collect::<syn::Result<Vec<_>>>()?;
        let ReturnType::Type(_, next) = &step.sig.output else {
            return Err(Error::new_spanned(&step.sig, Step::UNENDED));
        };
        let function = &step.sig.ident;
        let name = format_ident!("{}", Step::camel(&function.to_string()));
        let visibility = &step.vis;
        let generics = owner.merged(&step.sig.generics);
        let (implemented, arguments, bounds) = generics.split_for_impl();
        let asking: Vec<&Ident> = asked.iter().map(|Asked { field, .. }| field).collect();
        let carried = held
            .iter()
            .filter(|Held { field, .. }| !asking.contains(&field))
            .map(|Held { field, owned, .. }| quote!(#field: #owned));
        let requested = asked.iter().map(|Asked { field, request }| quote!(#field: #request));
        let bound: Vec<&Ident> = held.iter().map(|Held { field, .. }| field).collect();
        let lent = held.iter().map(|Held { argument, .. }| argument);
        let unused = asking.iter().filter(|field| !bound.contains(field)).map(|field| quote!(#field: _,));
        let heard: Vec<Ident> =
            asking.iter().map(|field| Ident::new(&format!("heard_{field}"), Span::mixed_site())).collect();
        let round = Round { name: format_ident!("{name}Asks"), visibility, asked };
        let (asks, cloned, answered, gathered) = if let [Asked { field, request }] = asked {
            let only = heard.first().map_or_else(TokenStream::new, ToTokens::to_token_stream);
            (request.to_token_stream(), quote!(::core::clone::Clone::clone(&self.#field)), only, None)
        } else {
            let round_name = &round.name;
            let heard_name = format_ident!("{name}Heard");
            let cloned = quote!(#round_name { #(#asking: ::core::clone::Clone::clone(&self.#asking)),* });
            let answered = quote!(#heard_name { #(#asking: #heard),* });
            (round_name.to_token_stream(), cloned, answered, Some(round.gathered(&heard_name)))
        };
        let host = owner.host.to_token_stream();
        Ok(quote! {
            #gathered

            #[derive(::core::fmt::Debug)]
            #visibility struct #name #generics #bounds {
                #(#requested,)*
                #(#carried,)*
            }

            impl #implemented ::machine::State for #name #arguments #bounds {
                type Asks = #asks;
                type Next = #next;

                fn asks(&self) -> #asks {
                    #cloned
                }

                fn next(self, #answered: <#asks as ::machine::Request>::Answer) -> #next {
                    let #name { #(#unused)* #(#bound,)* } = self;
                    <#host>::#function(#(#lent,)* #(#heard),*)
                }
            }
        })
    }

    fn camel(snake: &str) -> String {
        let marked = snake.chars().scan('_', |before, letter| {
            let start = *before == '_';
            *before = letter;
            Some((letter != '_').then(|| if start { letter.to_ascii_uppercase() } else { letter }))
        });
        marked.flatten().collect()
    }
}

impl Round<'_> {
    fn gathered(&self, heard_name: &Ident) -> TokenStream {
        let Round { name, visibility, asked } = self;
        let fields: Vec<&Ident> = asked.iter().map(|Asked { field, .. }| field).collect();
        let requests: Vec<&Type> = asked.iter().map(|Asked { request, .. }| request).collect();
        quote! {
            #[derive(::core::clone::Clone, ::core::fmt::Debug)]
            #visibility struct #name {
                #(#fields: #requests,)*
            }

            #[derive(::core::fmt::Debug)]
            #visibility struct #heard_name {
                #(#fields: <#requests as ::machine::Request>::Answer,)*
            }

            impl ::machine::Request for #name {
                type Answer = #heard_name;

                fn asked(&self, now: ::timer_ports::Wall) -> ::machine::Asked {
                    ::machine::Asked::gathered(::std::vec![#(::machine::Request::asked(&self.#fields, now)),*])
                }

                fn heard(&self, answered: &::machine::Answered, now: ::timer_ports::Wall) -> #heard_name {
                    let asked = [#(::machine::Request::asked(&self.#fields, now)),*];
                    let mut split = answered.split(&asked).into_iter();
                    #heard_name {
                        #(#fields: ::machine::Request::heard(
                            &self.#fields,
                            &split.next().unwrap_or_else(|| ::machine::Answered::All(::std::vec::Vec::new())),
                            now,
                        ),)*
                    }
                }
            }
        }
    }
}

impl syn::parse::Parse for Asked {
    fn parse(input: syn::parse::ParseStream<'_>) -> syn::Result<Asked> {
        let field = input.parse::<Ident>().map_err(|error| Error::new(error.span(), Step::UNASKED))?;
        input.parse::<Token![:]>().map_err(|error| Error::new(error.span(), Step::UNASKED))?;
        Ok(Asked { field, request: input.parse()? })
    }
}
