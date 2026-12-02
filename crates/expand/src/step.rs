use proc_macro2::{Ident, Span, TokenStream};
use quote::{format_ident, quote};
use syn::{Error, FnArg, ItemFn, Pat, PatType, ReturnType, Token, Type};

#[derive(Debug)]
pub struct Step;

#[derive(Debug)]
struct Asked {
    field: Ident,
    request: Type,
}

impl Step {
    const UNASKED: &'static str = "a step names the request its state asks: #[asks(field: Request)]";
    const UNHEARD: &'static str = "a step takes its state's fields, each `name: Type`, then the answer last";
    const UNENDED: &'static str = "a step returns the state it goes to next";

    #[must_use]
    pub fn expanded(attributes: TokenStream, item: TokenStream) -> TokenStream {
        let asked = syn::parse2::<Asked>(attributes);
        let step = syn::parse2::<ItemFn>(item);
        match asked.and_then(|asked| Ok((asked, step?))).and_then(|(asked, step)| Step::expansion(&asked, step)) {
            Ok(expansion) => expansion,
            Err(error) => error.to_compile_error(),
        }
    }

    fn named(param: &FnArg) -> syn::Result<(&Ident, &Type)> {
        let FnArg::Typed(PatType { pat, ty, .. }) = param else { return Err(Error::new_spanned(param, Step::UNHEARD)) };
        let Pat::Ident(named) = pat.as_ref() else { return Err(Error::new_spanned(pat, Step::UNHEARD)) };
        Ok((&named.ident, ty.as_ref()))
    }

    fn expansion(asked: &Asked, step: ItemFn) -> syn::Result<TokenStream> {
        let Asked { field, request } = asked;
        let inputs: Vec<&FnArg> = step.sig.inputs.iter().collect();
        let (_answer, held) = inputs.split_last().ok_or_else(|| Error::new_spanned(&step.sig, Step::UNHEARD))?;
        let held = held.iter().map(|param| Step::named(param)).collect::<syn::Result<Vec<_>>>()?;
        let ReturnType::Type(_, next) = &step.sig.output else {
            return Err(Error::new_spanned(&step.sig, Step::UNENDED));
        };
        let function = &step.sig.ident;
        let name = format_ident!("{}", Step::camel(&function.to_string()));
        let visibility = &step.vis;
        let generics = &step.sig.generics;
        let (implemented, arguments, bounds) = generics.split_for_impl();
        let fields = held
            .iter()
            .filter(|(named, _)| *named != field)
            .map(|(named, written)| quote!(#visibility #named: #written));
        let bound: Vec<&Ident> = held.iter().map(|(named, _)| *named).collect();
        let unused = held.iter().all(|(named, _)| *named != field).then(|| quote!(#field: _,));
        let answer = Ident::new("answer", Span::mixed_site());
        Ok(quote! {
            #[derive(::core::fmt::Debug)]
            #visibility struct #name #generics #bounds {
                #visibility #field: #request,
                #(#fields,)*
            }

            impl #implemented ::machine::State for #name #arguments #bounds {
                type Asks = #request;
                type Next = #next;

                fn asks(&self) -> #request {
                    ::core::clone::Clone::clone(&self.#field)
                }

                fn next(self, #answer: <#request as ::machine::Request>::Answer) -> #next {
                    let #name { #unused #(#bound,)* } = self;
                    self::#function(#(#bound,)* #answer)
                }
            }

            #step
        })
    }

    fn camel(snake: &str) -> String {
        snake
            .split('_')
            .flat_map(|word| {
                let mut letters = word.chars();
                letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>())
            })
            .collect()
    }
}

impl syn::parse::Parse for Asked {
    fn parse(input: syn::parse::ParseStream<'_>) -> syn::Result<Asked> {
        let field = input.parse::<Ident>().map_err(|error| Error::new(error.span(), Step::UNASKED))?;
        input.parse::<Token![:]>().map_err(|error| Error::new(error.span(), Step::UNASKED))?;
        Ok(Asked { field, request: input.parse()? })
    }
}
