use grammar::Grammar;
use id_ports::Uid;
use number_ports::Count;

#[test]
fn a_user_id_reads_the_number_on_the_first_line_id_prints() {
    assert_eq!(Uid::read("501\n"), Some(Uid::new(Count::new(501))));
    assert_eq!(Uid::read("0"), Some(Uid::new(Count::new(0))));
    assert_eq!(Uid::read("501\n502\n"), Some(Uid::new(Count::new(501))));
}

#[test]
fn a_user_id_reads_nothing_from_an_empty_or_unnumbered_printing() {
    assert_eq!(Uid::read(""), None);
    assert_eq!(Uid::read("root\n"), None);
    assert!(Uid::parsed("-1").is_err());
}
