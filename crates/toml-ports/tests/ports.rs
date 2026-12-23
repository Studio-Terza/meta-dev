use file_ports::Text;
use json_derive::Ours;
use number_ports::{Count, Ordinal};
use toml_ports::{Placed, Toml};

#[derive(Ours, serde::Deserialize, serde::Serialize, Clone, Debug, PartialEq, Eq)]
struct Notice {
    headline: Text,
    lines: Vec<Text>,
}

#[derive(serde::Deserialize, Debug)]
struct Spoken {
    name: Placed<Text>,
    held: Held,
}

#[derive(serde::Deserialize, Debug)]
struct Held {
    word: Placed<Text>,
}

#[test]
fn a_value_reads_back_from_the_toml_it_is_written_as() {
    let told = Notice { headline: Text::from("a gate tripped"), lines: ["first", "second"].map(Text::from).to_vec() };
    let expected = "headline = \"a gate tripped\"\nlines = [\"first\", \"second\"]\n";
    let written = Toml::written(&told).map_err(|unwritten| unwritten.to_string());
    let read = |text: &str| Toml::read::<Notice>(&Text::from(text)).map_err(|unread| unread.to_string());
    assert_eq!(written, Ok(Text::from(expected)));
    assert_eq!(read(expected), Ok(told));
    assert!(read("headline = 7").is_err());
    assert!(read("[").is_err());
}

#[test]
fn a_placed_value_keeps_what_it_read_and_the_line_of_the_text_it_was_read_from() {
    let text = Text::from("name = \"a line\"\n\n[held]\nword = \"spoken\"\n");
    let read = Toml::read::<Spoken>(&text).map_err(|unread| unread.to_string());
    let placed = read
        .map(|spoken| [spoken.name, spoken.held.word].map(|placed| (placed.read().to_string(), placed.line(&text))));
    let fourth = Ordinal::past(Count::new(3));
    assert_eq!(placed, Ok([("a line".to_owned(), Ordinal::default()), ("spoken".to_owned(), fourth)]));
}
