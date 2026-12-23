use digest_ports::{Digested, Hexed};
use file_ports::Text;

const NOTHING: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const LETTERS: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn a_digest_of_text_is_the_published_sha_256_of_its_bytes() {
    let digested = ["", "abc"].map(|text| Digested::of(&Text::from(text)).to_string());
    assert_eq!(digested, [NOTHING, LETTERS]);
}

#[test]
fn the_leading_int_of_a_digest_spells_the_first_eight_figures_of_its_hex() {
    let leading = ["", "abc"].map(|text| format!("{:08x}", i32::from(Digested::of(&Text::from(text)))));
    assert_eq!([NOTHING, LETTERS].map(|hex| hex.get(..8)), leading.each_ref().map(|figures| Some(figures.as_str())));
}

#[test]
fn twenty_bytes_of_hex_read_back_as_they_are_shown_and_no_other_text_reads() {
    let named = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(named.parse::<Hexed>().map(|held| held.to_string()), Ok(named.to_owned()));
    assert!(["not hex at all", "01010101", NOTHING, ""].map(str::parse::<Hexed>).iter().all(Result::is_err));
}
