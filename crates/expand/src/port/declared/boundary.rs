use proc_macro2::{Ident, Span};
use quote::{ToTokens, format_ident};
use syn::LitStr;

#[derive(Clone, Copy, Debug)]
pub enum Derivation {
    Filler,
    OpsModule,
    Ported,
    Unreleased,
}

#[derive(strum::VariantArray, Clone, Copy, Debug)]
pub enum Constant {
    Name,
    Release,
}

pub struct Spelling;

impl Spelling {
    pub fn derived(caller: &Ident, derivation: Derivation) -> Ident {
        match derivation {
            Derivation::Filler => Ident::new(&format!("{caller}Filler"), caller.span()),
            Derivation::OpsModule => Ident::new(&Self::ops_module_text(caller), caller.span()),
            Derivation::Ported => Ident::new(&format!("{caller}Port"), caller.span()),
            Derivation::Unreleased => Ident::new(&format!("{caller}Unreleased"), caller.span()),
        }
    }

    fn ops_module_text(caller: &Ident) -> String {
        let text = caller.to_string();
        let gaps =
            std::iter::once(None).chain(text.chars().skip(1).map(|letter| letter.is_ascii_uppercase().then_some('_')));
        let snake: String =
            text.chars().zip(gaps).flat_map(|(letter, gap)| gap.into_iter().chain(letter.to_lowercase())).collect();
        format!("{snake}_ops")
    }

    pub fn camel(method: &Ident) -> Ident {
        let text = method.to_string();
        let raised = std::iter::once('_').chain(text.chars()).map(|before| before == '_');
        let camel: String = text
            .chars()
            .zip(raised)
            .filter(|(letter, _)| *letter != '_')
            .flat_map(|(letter, upper)| if upper { letter.to_uppercase().collect::<Vec<char>>() } else { vec![letter] })
            .collect();
        Ident::new(&camel, method.span())
    }

    pub fn input(position: usize) -> Ident {
        format_ident!("input{position}")
    }

    pub fn method_path(caller: &impl ToTokens, method: &Ident) -> LitStr {
        LitStr::new(&format!("::{}::{method}", caller.to_token_stream()), method.span())
    }

    pub fn constant(constant: Constant) -> Ident {
        match constant {
            Constant::Name => Ident::new("NAME", Span::call_site()),
            Constant::Release => Ident::new("RELEASE", Span::call_site()),
        }
    }

    pub fn type_path(ident: &Ident, constant: Constant) -> LitStr {
        match constant {
            Constant::Name => LitStr::new(&format!("::{ident}"), ident.span()),
            Constant::Release => LitStr::new(&format!("::{ident}::release"), ident.span()),
        }
    }
}
