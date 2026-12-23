use file_ports::Text;
use json_ports::{Fields, Foreign, Grammar, Json, Lenient, Ours, Provenance, Raw, Switch, Unread};
use test_failure::{Failed, Passed};
use toml_derive::Configured;
use toml_ports::Configured;

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, PartialEq, Eq)]
struct Line {
    name: Text,
    at: Text,
}

#[derive(Configured, serde::Deserialize, Debug)]
#[configured("lines.toml")]
struct Lines {
    written: Text,
    line: Line,
}

#[derive(Debug, PartialEq, Eq)]
struct Lone(char);

impl Provenance for Line {
    type Origin = Ours;
}

impl Provenance for Lone {
    type Origin = Foreign;
}

impl Grammar for Lone {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Lone, Unread> {
        text.as_ref().parse().map(Lone).map_err(|_unnumbered| Unread)
    }
}

#[test]
fn a_value_reads_back_from_the_json_it_is_written_as_compactly_or_prettily() -> Result<Passed, Failed> {
    let Lines { written, line } = Lines::configured()?;
    let pretty = Json::Pretty.written(&line)?;
    Passed::all([
        Passed::equal(&Json::Compact.written(&line)?, &written),
        Passed::equal(&pretty.as_ref().as_bytes().last(), &Some(&b'\n')),
        Passed::equal(&Json::read::<Line>(&written)?, &line),
        Passed::equal(&Json::read::<Line>(&pretty)?, &line),
    ])
}

#[test]
fn json_that_names_no_value_of_the_read_type_is_refused_with_what_it_said() {
    let lacking = Json::read::<Line>(&Text::from(r#"{"name":"a line"}"#));
    assert!(lacking.is_err_and(|unread| unread.to_string().contains("missing field")));
    assert!(Json::read::<Line>(&Text::from("[]")).is_err());
}

#[test]
fn a_stream_of_json_values_is_read_one_value_at_a_time() -> Result<Passed, Failed> {
    let Lines { written, line } = Lines::configured()?;
    let stream = format!("{written}\n{}\n", r#"{"name":"another","at":"eight"}"#);
    let every = |text: &str| {
        Json::every::<Line>(&Text::from(text))
            .map(|read| read.map_err(|unread| unread.to_string()))
            .collect::<Result<Vec<Line>, String>>()
    };
    let another = Line { name: Text::from("another"), at: Text::from("eight") };
    Passed::all([
        Passed::equal(&every(&stream), &Ok(vec![line, another])),
        Passed::equal(&every(""), &Ok(Vec::new())),
        Passed::equal(&every("[]").is_err(), &true),
    ])
}

#[test]
fn raw_fields_keep_their_json_until_a_reader_decodes_the_field_it_wants() -> Result<Passed, Failed> {
    let Lines { written, line } = Lines::configured()?;
    let fields = Json::read::<Fields>(&Text::from(r#"{"line":{"name":"a line","at":7},"spare":2}"#))?;
    let without = Json::Compact.written(&fields.without(&Text::from("spare")))?;
    let numbered = Json::read::<Raw>(&Text::from("7"))?;
    Passed::all([
        Passed::equal(&without, &Text::from(r#"{"line":{"name":"a line","at":7}}"#)),
        Passed::equal(&Json::read::<Raw>(&written)?.decoded::<Line>()?, &line),
        Passed::equal(&numbered.decoded::<Line>().is_err(), &true),
    ])
}

#[test]
fn a_lenient_reading_keeps_the_value_it_knows_and_forgets_the_json_it_does_not() -> Result<Passed, Failed> {
    let Lines { written, line } = Lines::configured()?;
    let known = Json::read::<Lenient<Line>>(&written)?;
    let unknown = Json::read::<Lenient<Line>>(&Text::from("[1, 2]"))?;
    Passed::all([
        Passed::equal(&known.read(), &Some(&line)),
        Passed::equal(&unknown.read(), &None),
        Passed::equal(&Result::<Line, Unread>::from(known), &Ok(line.clone())),
        Passed::equal(&Result::<Line, Unread>::from(unknown), &Err(Unread)),
    ])
}

#[test]
fn a_grammar_reads_the_text_it_knows_and_nothing_from_text_it_does_not() {
    assert_eq!(Lone::read(&Text::from("7")), Some(Lone('7')));
    assert_eq!(Lone::read(&Text::from("seven")), None);
    assert_eq!(Lone::parsed(&Text::from("seven")), Err(Unread));
}

#[test]
fn a_switch_is_on_when_the_json_said_true_and_off_when_it_said_false() {
    let read = |text: &str| Json::read::<Switch>(&Text::from(text)).map_err(|unread| unread.to_string());
    assert_eq!(read("true"), Ok(Switch::On));
    assert_eq!(read("false"), Ok(Switch::Off));
    let written = Json::Compact.written(&vec![Switch::On, Switch::Off]).map_err(|unwritten| unwritten.to_string());
    assert_eq!(written, Ok(Text::from("[true,false]")));
}
