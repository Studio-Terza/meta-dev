use digest_ports::{Digested, Hex};

const NOTHING: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const LETTERS: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn a_digest_of_bytes_is_the_published_sha_256_of_those_bytes() {
    assert_eq!(Digested::of(b"").shown(), NOTHING);
    assert_eq!(Digested::of(b"abc").shown(), LETTERS);
    assert_ne!(Digested::of(b"abc"), Digested::of(b"abd"));
}

#[test]
fn the_leading_int_of_a_digest_spells_the_first_eight_figures_of_its_hex() {
    let leading = |bytes: &[u8]| format!("{:08x}", Digested::of(bytes).leading());
    assert_eq!(NOTHING.get(..8), Some(leading(b"").as_str()));
    assert_eq!(LETTERS.get(..8), Some(leading(b"abc").as_str()));
}

#[test]
fn every_digest_reads_back_from_its_hex_and_a_misspelled_hex_reads_as_nothing() {
    let digest = Digested::of(b"a transcript line");
    assert_eq!(Hex::decoded::<32>(&digest.shown()).map(Hex::encoded), Some(digest.shown()));
    assert_eq!(Hex::decoded::<32>(NOTHING).map(Hex::encoded), Some(Digested::of(b"").shown()));
    assert_eq!(Hex::decoded::<32>("not hex at all"), None);
    assert_eq!(Hex::decoded::<32>(&Hex::encoded([1_u8; 4])), None);
    assert_eq!(Hex::decoded::<4>(&Hex::encoded([1_u8, 2, 3, 4])), Some([1, 2, 3, 4]));
}
