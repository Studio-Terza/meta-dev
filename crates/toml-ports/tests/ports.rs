use json_derive::Ours;
use newtype::Newtype;
use newtype_derive::{Deserialize, Newtype, Serialize};
use toml_ports::{Placed, Toml};

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Headline(String);

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Said(String);

#[derive(Ours, serde::Deserialize, serde::Serialize, Clone, Debug, PartialEq, Eq)]
struct Notice {
    headline: Headline,
    lines: Vec<Said>,
}

#[derive(serde::Deserialize, Debug)]
struct Spoken {
    name: Placed<Said>,
    held: Held,
}

#[derive(serde::Deserialize, Debug)]
struct Held {
    word: Placed<Said>,
}

#[derive(Debug, PartialEq, Eq)]
struct Reading {
    name: Said,
    named: usize,
    word: Said,
    worded: usize,
}

impl Notice {
    const WRITTEN: &'static str = "headline = \"a gate tripped\"\nlines = [\"first\", \"second\"]\n";
    const SPOKEN: &'static str = "name = \"a line\"\n\n[held]\nword = \"spoken\"\n";

    fn told() -> Notice {
        Notice {
            headline: Headline::new(String::from("a gate tripped")),
            lines: vec![Said::new(String::from("first")), Said::new(String::from("second"))],
        }
    }
}

impl Reading {
    fn of(spoken: &Spoken) -> Reading {
        Reading {
            name: spoken.name.read().clone(),
            named: spoken.name.line(Notice::SPOKEN),
            word: spoken.held.word.read().clone(),
            worded: spoken.held.word.line(Notice::SPOKEN),
        }
    }
}

#[test]
fn a_value_reads_back_from_the_toml_it_is_written_as() {
    let written = Toml::written(&Notice::told()).map_err(|unwritten| unwritten.to_string());
    let read = |text: &str| Toml::read::<Notice>(text).map_err(|unread| unread.to_string());
    assert_eq!(written.as_deref(), Ok(Notice::WRITTEN));
    assert_eq!(read(Notice::WRITTEN), Ok(Notice::told()));
    assert!(read("headline = 7").is_err());
    assert!(read("[").is_err());
}

#[test]
fn a_placed_value_keeps_what_it_read_and_the_line_of_the_text_it_was_read_from() {
    let read = Toml::read::<Spoken>(Notice::SPOKEN).map_err(|unread| unread.to_string());
    let placed = read.as_ref().map(Reading::of).map_err(ToString::to_string);
    let said = Reading {
        name: Said::new(String::from("a line")),
        named: 1,
        word: Said::new(String::from("spoken")),
        worded: 4,
    };
    assert_eq!(placed, Ok(said));
}
