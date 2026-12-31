mod setting;

use syn::punctuated::Punctuated;
use syn::{Attribute, Expr, Stmt, Token, Type, WherePredicate, parse_quote};

pub use setting::Checking;
use setting::Setting;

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

    fn strategy(&self) -> Option<&Expr> {
        self.declared.iter().find_map(|setting| match setting {
            Setting::Strategy(strategy) => Some(strategy.as_ref()),
            Setting::Checked => None,
        })
    }

    pub fn required(&self, inner: &Type) -> Vec<WherePredicate> {
        match self.strategy() {
            None => vec![
                parse_quote!(Self: ::core::fmt::Debug),
                parse_quote!(#inner: ::proptest::arbitrary::Arbitrary + 'static),
                parse_quote!(<#inner as ::proptest::arbitrary::Arbitrary>::Strategy: 'static),
            ],
            Some(_) => vec![parse_quote!(Self: ::core::fmt::Debug), parse_quote!(Self: 'static)],
        }
    }

    pub fn parameters(&self, inner: &Type) -> Type {
        self.strategy().map_or_else(
            || parse_quote!(<#inner as ::proptest::arbitrary::Arbitrary>::Parameters),
            |_| parse_quote!(()),
        )
    }

    pub fn source(&self, inner: &Type) -> Vec<Stmt> {
        match self.strategy() {
            Some(strategy) => parse_quote!(let _ = parameters; let inner = #strategy;),
            None => parse_quote!(let inner = ::proptest::arbitrary::any_with::<#inner>(parameters);),
        }
    }

    pub fn checking(&self) -> Checking {
        let checked = self.declared.iter().find_map(|setting| match setting {
            Setting::Checked => Some(Checking::Checked),
            Setting::Strategy(_) => None,
        });
        checked.unwrap_or(Checking::Unchecked)
    }
}
