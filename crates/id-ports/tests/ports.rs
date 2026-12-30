use grammar::Spelt;
use id_ports::Uid;
use newtype::Newtype;

#[test]
fn a_user_id_reads_the_number_on_the_first_line_id_prints() {
    assert_eq!(Uid::spelled("501\n"), Some(Uid::new(501)));
    assert_eq!(Uid::spelled("0"), Some(Uid::new(0)));
    assert_eq!(Uid::spelled("501\n502\n"), Some(Uid::new(501)));
}

#[test]
fn a_user_id_reads_nothing_from_an_empty_or_unnumbered_printing() {
    assert_eq!(["", "root\n", "-1"].map(Uid::spelled), [None; 3]);
}
