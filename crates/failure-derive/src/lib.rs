use expand::tree::Embedded;
use file_ports::{Disk, Location};
use proc_macro::TokenStream;

#[proc_macro_derive(Embedded, attributes(embedded))]
pub fn derive_embedded(input: TokenStream) -> TokenStream {
    let calling = input.clone().into_iter().next().and_then(|named| named.span().local_file()).map(Location::from);
    let base = calling.and_then(|file| file.parent()).unwrap_or_default();
    Embedded::read(input.into(), &Disk, &base).into()
}
