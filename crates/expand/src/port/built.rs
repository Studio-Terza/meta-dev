use file_ports::Text;
use quote::quote;

use crate::expansion::Expansion;
use crate::item::Item;
use crate::marks::{Listed, Marker, Worded};
use crate::refused::Refused;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Built;

#[derive(derive_more::Display, Debug)]
#[display("CARGO_BIN_EXE_{_0}")]
struct Placed(Text);

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("a built program is one of the package's own binaries, by name: #[built(\"name\")]")]
    Unnamed,
}

impl Expansion for Built {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { name, marks, .. } = item;
        let marked: Vec<Listed<Worded>> = marks.read(Marker::Built)?;
        let program = marked.into_iter().flatten().next().ok_or_else(|| Refused::at(&name, Refusal::Unnamed))?;
        let placed = Placed(Text::from(&program)).to_string();
        let expansion = quote! {
            impl ::dispatch_ports::Built for #name {
                fn built() -> ::file_ports::Text {
                    ::file_ports::Text::from(::core::env!(#placed))
                }
            }
        };
        Ok(expansion.into())
    }
}
