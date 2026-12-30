use file_ports::Line;
use json_derive::Ours;
use json_ports::Format;
use newtype::Newtype;
use newtype_derive::{Deserialize, Newtype, Serialize};
use toml_ports::{Spanned, Toml};

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Headline(String);

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Said(String);

#[derive(Ours, serde::Deserialize, serde::Serialize, Clone, Debug, PartialEq, Eq)]
struct Notice {
    headline: Headline,
    lines: Vec<Said>,
}

#[derive(json_derive::Foreign, serde::Deserialize, Debug)]
struct Spoken {
    name: Spanned<Said>,
    held: Held,
}

#[derive(serde::Deserialize, Debug)]
struct Held {
    word: Spanned<Said>,
}

#[derive(Debug, PartialEq, Eq)]
struct Reading {
    name: Said,
    named: Line,
    word: Said,
    worded: Line,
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
            name: spoken.name.get_ref().clone(),
            named: Toml::line(&spoken.name, Notice::SPOKEN),
            word: spoken.held.word.get_ref().clone(),
            worded: Toml::line(&spoken.held.word, Notice::SPOKEN),
        }
    }
}

#[test]
fn a_value_reads_back_from_the_toml_it_is_written_as() {
    let written = Toml::written(&Notice::told()).map(|text| text.to_string()).map_err(|failed| failed.to_string());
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
        named: Line::from(1),
        word: Said::new(String::from("spoken")),
        worded: Line::from(4),
    };
    assert_eq!(placed, Ok(said));
}
