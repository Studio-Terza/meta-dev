use proc_macro2::TokenStream;
use quote::quote;
use syn::{Ident, Type};

use super::definition::Declared;
use super::method::{Method, Parameter};

pub struct Delegation;

struct Acquiring<'method> {
    name: &'method Ident,
    held: &'method Type,
}

impl Delegation {
    pub fn rendered(declared: &Declared) -> TokenStream {
        let acquiring: Vec<Acquiring<'_>> = declared
            .methods()
            .iter()
            .filter_map(|method| method.returned().acquired().map(|held| Acquiring { name: method.name(), held }))
            .collect();
        match acquiring.first() {
            None => {
                let name = declared.caller_name();
                let filler = declared.filler_name();
                let items = declared.methods().iter().map(|method| Delegation::delegated_item(method, &quote!(self)));
                quote! {
                    impl<'run, F: #filler> #name for ::port_core::Port<'run, F> {
                        #(#items)*
                    }
                }
            }
            Some(_first) => Delegation::ledgered(declared, &acquiring),
        }
    }

    fn ledgered(declared: &Declared, acquiring: &[Acquiring<'_>]) -> TokenStream {
        let name = declared.caller_name();
        let filler = declared.filler_name();
        let ported = declared.ported_name();
        let unreleased = declared.unreleased_name();
        let visibility = declared.visibility();
        let names: Vec<&Ident> = acquiring.iter().map(|method| method.name).collect();
        let failures: Vec<TokenStream> = acquiring
            .iter()
            .map(|method| {
                let held = method.held;
                quote!(<<#held as ::port_core::Holds>::Resource as ::port_core::Release>::Failure)
            })
            .collect();
        let items = declared.methods().iter().map(|method| Delegation::delegated_item(method, &quote!(self.port)));
        quote! {
            #[derive(Debug)]
            #visibility struct #ported<'run, F> {
                port: ::port_core::Port<'run, F>,
                #(#names: ::port_core::Ledger<#failures>,)*
            }

            #[derive(Debug)]
            #visibility struct #unreleased {
                #(pub #names: ::std::vec::Vec<#failures>,)*
            }

            impl<'run, F> #ported<'run, F> {
                #[must_use]
                pub fn new(port: ::port_core::Port<'run, F>) -> #ported<'run, F> {
                    #ported { port, #(#names: ::port_core::Ledger::default(),)* }
                }

                #[must_use]
                pub fn unreleased(self) -> #unreleased {
                    #unreleased { #(#names: self.#names.unreleased(),)* }
                }
            }

            impl<'run, F> ::std::ops::Deref for #ported<'run, F> {
                type Target = ::port_core::Port<'run, F>;

                fn deref(&self) -> &::port_core::Port<'run, F> {
                    &self.port
                }
            }

            impl<F> ::port_core::Metered for #ported<'_, F> {
                fn meter(&self) -> ::port_core::Meter<'_> {
                    self.port.meter()
                }
            }

            impl<'run, F: #filler> #name for #ported<'run, F> {
                #(#items)*
            }
        }
    }

    fn delegated_item(method: &Method, port: &TokenStream) -> TokenStream {
        let name = method.name();
        let generics = method.generics();
        let bounds = &generics.where_clause;
        let parameters = method.parameters();
        let arguments = parameters.iter().map(Parameter::name);
        let output = method.output();
        let counting = method.returned().counting();
        let ledger = method.returned().acquired().map(|_held| quote!(&self.#name,));
        quote! {
            fn #name #generics (&self #(, #parameters)*) #output #bounds {
                #port.#counting(#ledger |filler: &F, pass| filler.#name(pass #(, #arguments)*))
            }
        }
    }
}
