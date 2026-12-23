use expand::Embed;
use file_ports::{Disk, Location};
use proc_macro::TokenStream;

#[proc_macro_derive(Configured, attributes(configured))]
pub fn derive_configured(input: TokenStream) -> TokenStream {
    let calling = input.clone().into_iter().next().and_then(|named| named.span().local_file()).map(Location::from);
    let base = calling.and_then(|file| file.parent()).unwrap_or_default();
    Embed::Configured.embedded(&input.into(), &Disk, &base).into()
}
