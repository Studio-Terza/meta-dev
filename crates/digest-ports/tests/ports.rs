use digest_ports::{Digested, Hex};

const NOTHING: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const LETTERS: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn a_digest_of_bytes_is_the_published_sha_256_of_those_bytes() {
    assert_eq!(Hex::encoded(Digested::of(b"").bytes()), NOTHING);
    assert_eq!(Hex::encoded(Digested::of(b"abc").bytes()), LETTERS);
    assert_ne!(Digested::of(b"abc"), Digested::of(b"abd"));
}

#[test]
fn every_digest_reads_back_from_its_hex_and_a_misspelled_hex_reads_as_nothing() {
    let digest = Digested::of(b"a transcript line");
    assert_eq!(Hex::decoded::<32>(&Hex::encoded(digest.bytes())), Some(digest.bytes()));
    assert_eq!(Hex::decoded::<32>(NOTHING), Some(Digested::of(b"").bytes()));
    assert_eq!(Hex::decoded::<32>("not hex at all"), None);
    assert_eq!(Hex::decoded::<32>(&Hex::encoded([1_u8; 4])), None);
    assert_eq!(Hex::decoded::<4>(&Hex::encoded([1_u8, 2, 3, 4])), Some([1, 2, 3, 4]));
}
