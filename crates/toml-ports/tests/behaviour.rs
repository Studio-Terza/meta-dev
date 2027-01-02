use std::process::ExitCode;

use file_ports::{Size, Text};
use test_failure::{Failed, Passed};
use toml_ports::Toml;

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Measured {
    #[serde(rename = "size")]
    _size: Size,
}

#[test]
fn text_that_does_not_read_says_why_and_text_that_does_says_nothing() -> Result<ExitCode, Failed> {
    let misread = |text: &str| Toml::misread::<Measured>(&Text::new(text.to_owned()));
    let unread = misread("size = \"large\"").map(|why| why.to_string().contains("size = \"large\""));
    Passed::equal(&(misread("size = 1"), unread), &(None, Some(true)))
}
