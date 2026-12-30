mod setting;

use proc_macro2::TokenStream;
use quote::quote;
use syn::punctuated::Punctuated;
use syn::{Attribute, Expr, Ident, Stmt, Token, Type, WherePredicate, parse_quote};

pub use setting::Checking;
use setting::{Expressed, Setting};

#[derive(Debug)]
pub struct Settings {
    declared: Vec<Setting>,
}

impl Settings {
    const ATTRIBUTE: &'static str = "newtype";

    pub fn declared(attributes: &[Attribute]) -> syn::Result<Settings> {
        let lists = attributes
            .iter()
            .filter(|attribute| attribute.path().is_ident(Self::ATTRIBUTE))
            .map(|attribute| attribute.parse_args_with(Punctuated::<Setting, Token![,]>::parse_terminated))
            .collect::<syn::Result<Vec<_>>>()?;
        Ok(Settings { declared: lists.into_iter().flatten().collect() })
    }

    fn expressed(&self, wanted: Expressed) -> Option<&Expr> {
        self.declared.iter().find_map(|setting| match setting {
            Setting::Expressed(named, expression) => (*named == wanted).then_some(expression.as_ref()),
            Setting::Checked => None,
        })
    }

    pub fn generated(&self) -> Option<TokenStream> {
        self.expressed(Expressed::Generate).map(|generate| quote!(#generate()))
    }

    pub fn constructed(&self, names: &[Ident]) -> Option<TokenStream> {
        self.expressed(Expressed::From).map(|from| quote!(#from(#(#names),*)))
    }

    pub fn required(&self, inner: &Type) -> Vec<WherePredicate> {
        match self.expressed(Expressed::Strategy) {
            None => vec![
                parse_quote!(Self: ::core::fmt::Debug),
                parse_quote!(#inner: ::proptest::arbitrary::Arbitrary + 'static),
                parse_quote!(<#inner as ::proptest::arbitrary::Arbitrary>::Strategy: 'static),
            ],
            Some(_) => vec![parse_quote!(Self: ::core::fmt::Debug), parse_quote!(Self: 'static)],
        }
    }

    pub fn parameters(&self, inner: &Type) -> Type {
        self.expressed(Expressed::Strategy).map_or_else(
            || parse_quote!(<#inner as ::proptest::arbitrary::Arbitrary>::Parameters),
            |_| parse_quote!(()),
        )
    }

    pub fn source(&self, inner: &Type) -> Vec<Stmt> {
        match self.expressed(Expressed::Strategy) {
            Some(strategy) => parse_quote!(let _ = parameters; let inner = #strategy;),
            None => parse_quote!(let inner = ::proptest::arbitrary::any_with::<#inner>(parameters);),
        }
    }

    pub fn checking(&self) -> Checking {
        self.declared.iter().find_map(Setting::checking).unwrap_or(Checking::Unchecked)
    }
}
