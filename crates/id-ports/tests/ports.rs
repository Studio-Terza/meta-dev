use std::fmt::Display;

use file_ports::Text;
use grammar::Grammar;
use id_ports::Uid;
use number_ports::Count;

struct Printed;

impl Printed {
    fn read(printed: impl Display) -> Option<Uid> {
        Uid::read(&Text::told(&printed))
    }
}

#[test]
fn a_user_id_reads_the_number_on_the_first_line_id_prints() {
    assert_eq!(Printed::read("501\n"), Some(Uid::new(Count::new(501))));
    assert_eq!(Printed::read("0"), Some(Uid::new(Count::new(0))));
    assert_eq!(Printed::read("501\n502\n"), Some(Uid::new(Count::new(501))));
}

#[test]
fn a_user_id_reads_nothing_from_an_empty_or_unnumbered_printing() {
    assert_eq!(["", "root\n", "-1"].map(Printed::read), [None; 3]);
}
