use digest_ports::{Digested, Hex, Stamp};

const NOTHING: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const LETTERS: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn a_digest_of_bytes_is_the_published_sha_256_of_those_bytes() {
    assert_eq!(Digested::of(b"").to_string(), NOTHING);
    assert_eq!(Digested::of(b"abc").to_string(), LETTERS);
    assert_ne!(Digested::of(b"abc"), Digested::of(b"abd"));
}

#[test]
fn a_stamp_is_the_first_four_bytes_of_its_schema_s_digest_and_reads_back_from_the_number_a_file_keeps() {
    let numbered = |schema: &str| format!("{:08x}", Stamp::of(schema));
    assert_eq!(Some(numbered("").as_str()), NOTHING.get(..8));
    assert_eq!(Some(numbered("abc").as_str()), LETTERS.get(..8));
    assert_eq!(Stamp::of("abc").to_string(), "-1166534977");
    assert_eq!(Stamp::of("abc"), Stamp::stored(-1_166_534_977));
    assert_ne!(Stamp::of("abc"), Stamp::of("abd"));
}

#[test]
fn every_digest_reads_back_from_its_hex_and_a_misspelled_hex_reads_as_nothing() {
    let shown = Digested::of(b"a transcript line").to_string();
    let again = |hex: &str| hex.parse::<Hex<32>>().map(|read| read.to_string());
    assert_eq!(again(&shown), Ok(shown));
    assert_eq!(again(NOTHING), Ok(Digested::of(b"").to_string()));
    assert!(again("not hex at all").is_err());
    assert!(again("01010101").is_err());
    assert_eq!("01020304".parse::<Hex<4>>().map(|read| read.to_string()), Ok(String::from("01020304")));
}
