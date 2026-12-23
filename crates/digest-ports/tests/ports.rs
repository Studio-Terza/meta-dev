use digest_ports::{Digested, Hexed};
use file_ports::Text;

#[test]
fn a_digest_of_text_is_the_published_sha_256_of_its_bytes() {
    let digested = ["", "abc"].map(|text| Digested::of(&Text::from(text)).to_string());
    let published = [
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    ];
    assert_eq!(digested, published);
}

#[test]
fn the_leading_int_of_a_digest_spells_the_first_eight_figures_of_its_hex() {
    let digested = ["", "abc"].map(|text| Digested::of(&Text::from(text)));
    let leading = digested.each_ref().map(|digest| format!("{:08x}", i32::from(*digest)));
    let whole = digested.each_ref().map(ToString::to_string);
    let figures = whole.each_ref().map(|hex| hex.get(..8));
    assert_eq!(figures, leading.each_ref().map(|shown| Some(shown.as_str())));
}

#[test]
fn twenty_bytes_of_hex_read_back_as_they_are_shown_and_no_other_text_reads() {
    let named = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(named.parse::<Hexed>().map(|held| held.to_string()), Ok(named.to_owned()));
    let longer = named.repeat(2);
    assert!(["not hex at all", "01010101", longer.as_str(), ""].map(str::parse::<Hexed>).iter().all(Result::is_err));
}
