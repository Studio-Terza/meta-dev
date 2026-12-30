use grammar::{Listing, Spelt};
use id_ports::Uid;
use newtype::Newtype;

#[test]
fn a_user_id_reads_the_number_id_prints_on_a_line_of_its_own() {
    assert_eq!(Uid::listed("501\n"), Ok(vec![Uid::new(501)]));
    assert_eq!(Uid::listed("0"), Ok(vec![Uid::new(0)]));
    assert_eq!(Uid::listed(""), Ok(Vec::new()));
}

#[test]
fn a_user_id_reads_nothing_from_a_line_that_is_not_a_number_alone() {
    assert_eq!(["", "root", "-1", "501 abc", "501\n"].map(Uid::spelled), [None; 5]);
    assert!(Uid::listed("501 abc\n").is_err());
}
