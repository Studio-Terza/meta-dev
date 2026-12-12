use proc_macro2::Ident;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Attribute, Error, ExprPath, Token, Type};

#[derive(Debug)]
enum Clause {
    From(Type),
    On(Type),
    To(Type),
    Step(Step),
}

#[derive(Debug)]
pub(crate) enum Step {
    By(ExprPath),
    Lent(ExprPath),
}

#[derive(Debug, Default)]
pub(crate) struct Clauses {
    pub from: Option<Type>,
    pub on: Option<Type>,
    pub to: Option<Type>,
    pub by: Option<Step>,
}

impl Clauses {
    const FROM: &'static str = "from";
    const ON: &'static str = "on";
    const TO: &'static str = "to";
    const BY: &'static str = "by";
    const LENT: &'static str = "lent";
    const UNKNOWN: &'static str = "a machine attribute names from, on, to, and by or lent";

    pub(crate) fn read(attribute: &Attribute) -> syn::Result<Clauses> {
        let clauses = attribute.parse_args_with(Punctuated::<Clause, Token![,]>::parse_terminated)?;
        Ok(clauses.into_iter().map(Clauses::from).reduce(Clauses::joined).unwrap_or_default())
    }

    fn joined(self, later: Clauses) -> Clauses {
        Clauses {
            from: later.from.or(self.from),
            on: later.on.or(self.on),
            to: later.to.or(self.to),
            by: later.by.or(self.by),
        }
    }
}

impl From<Clause> for Clauses {
    fn from(clause: Clause) -> Clauses {
        let empty = Clauses::default();
        match clause {
            Clause::From(from) => Clauses { from: Some(from), ..empty },
            Clause::On(on) => Clauses { on: Some(on), ..empty },
            Clause::To(to) => Clauses { to: Some(to), ..empty },
            Clause::Step(by) => Clauses { by: Some(by), ..empty },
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
            input.parse().map(|by| Clause::Step(Step::By(by)))
        } else if name == Clauses::LENT {
            input.parse().map(|lent| Clause::Step(Step::Lent(lent)))
        } else {
            Err(Error::new_spanned(name, Clauses::UNKNOWN))
        }
    }
}
