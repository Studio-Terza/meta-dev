use proc_macro2::Ident;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Attribute, Error, ExprPath, Token, Type};

#[derive(Debug)]
enum Clause {
    From(Type),
    On(Type),
    To(Type),
    By(ExprPath),
}

#[derive(Debug, Default)]
pub(crate) struct Clauses {
    pub from: Option<Type>,
    pub on: Option<Type>,
    pub to: Option<Type>,
    pub by: Option<ExprPath>,
}

impl Clauses {
    const FROM: &'static str = "from";
    const ON: &'static str = "on";
    const TO: &'static str = "to";
    const BY: &'static str = "by";
    const UNKNOWN: &'static str = "a machine attribute names from, on, to and by";

    pub(crate) fn read(attribute: &Attribute) -> syn::Result<Clauses> {
        let clauses = attribute.parse_args_with(Punctuated::<Clause, Token![,]>::parse_terminated)?;
        Ok(clauses.into_iter().fold(Clauses::default(), Clauses::with))
    }

    fn with(self, clause: Clause) -> Clauses {
        match clause {
            Clause::From(from) => Clauses { from: Some(from), ..self },
            Clause::On(on) => Clauses { on: Some(on), ..self },
            Clause::To(to) => Clauses { to: Some(to), ..self },
            Clause::By(by) => Clauses { by: Some(by), ..self },
        }
    }
}

impl Parse for Clause {
    fn parse(input: ParseStream<'_>) -> syn::Result<Clause> {
        let name: Ident = input.parse()?;
        input.parse::<Token![=]>()?;
        if name == Clauses::FROM {
            input.parse().map(Clause::From)
        } else if name == Clauses::ON {
            input.parse().map(Clause::On)
        } else if name == Clauses::TO {
            input.parse().map(Clause::To)
        } else if name == Clauses::BY {
            input.parse().map(Clause::By)
        } else {
            Err(Error::new_spanned(name, Clauses::UNKNOWN))
        }
    }
}
