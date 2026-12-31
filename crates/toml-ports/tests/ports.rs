use json_derive::Ours;
use json_ports::Format;
use newtype::Newtype;
use newtype_derive::{Deserialize, Newtype, Serialize};
use toml_ports::Toml;

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Headline(String);

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Said(String);

#[derive(Ours, serde::Deserialize, serde::Serialize, Clone, Debug, PartialEq, Eq)]
struct Notice {
    headline: Headline,
    lines: Vec<Said>,
}

impl Notice {
    const WRITTEN: &'static str = "headline = \"a gate tripped\"\nlines = [\"first\", \"second\"]\n";

    fn told() -> Notice {
        Notice {
            headline: Headline::new(String::from("a gate tripped")),
            lines: vec![Said::new(String::from("first")), Said::new(String::from("second"))],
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
