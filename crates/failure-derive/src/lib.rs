use expand::tree::Embedded;
use file_ports::{Disk, Files, Location};
use proc_macro::TokenStream;

#[proc_macro_derive(Embedded, attributes(embedded))]
pub fn derive_embedded(input: TokenStream) -> TokenStream {
    let calling = input.clone().into_iter().next().and_then(|named| named.span().local_file()).map(Location::from);
    let written = calling.and_then(|file| file.parent()).unwrap_or_default();
    let base = match Disk.canonical(&written) {
        Ok(resolved) => resolved,
        Err(_unresolved) => written,
    };
    Embedded::read(input.into(), &Disk, &base).into()
}
