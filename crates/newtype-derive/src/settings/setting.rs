use syn::parse::{Parse, ParseStream};
use syn::{Expr, Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checking {
    Unchecked,
    Checked,
}

mod keyword {
    syn::custom_keyword!(checked);
    syn::custom_keyword!(strategy);
}

#[derive(Debug)]
pub enum Setting {
    Checked,
    Strategy(Box<Expr>),
}

impl Parse for Setting {
    fn parse(input: ParseStream<'_>) -> syn::Result<Setting> {
        let look = input.lookahead1();
        if look.peek(keyword::checked) {
            input.parse::<keyword::checked>().map(|_| Setting::Checked)
        } else if look.peek(keyword::strategy) {
            input.parse::<keyword::strategy>()?;
            input.parse::<Token![=]>()?;
            input.parse().map(|strategy| Setting::Strategy(Box::new(strategy)))
        } else {
            Err(look.error())
        }
    }
}
