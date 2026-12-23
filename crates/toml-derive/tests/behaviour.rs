use number_ports::Count;
use toml_derive::Configured;
use toml_ports::Configured;

#[derive(Configured, serde::Deserialize, Debug, PartialEq, Eq)]
#[configured("bars.toml")]
struct Bars {
    turns: Count,
}

#[derive(Configured, serde::Deserialize, Debug)]
#[configured("bars.toml")]
struct Missing {
    #[serde(rename = "absent")]
    _absent: Count,
}

#[test]
fn a_config_reads_as_its_file_says_and_a_key_the_file_lacks_is_refused() {
    let read = Bars::configured().map_err(|unread| unread.to_string());
    assert_eq!(read, Ok(Bars { turns: Count::new(3) }));
    assert!(Missing::configured().is_err());
}
