use design_messages::Day;

#[test]
fn a_day_is_written_as_a_year_a_month_and_a_day_and_nothing_else() {
    let shown = |text: &str| text.parse::<Day>().map(|day| day.to_string()).map_err(|why| why.to_string());
    let refused = || Err(String::from("a day is written YYYY-MM-DD"));
    assert_eq!(shown("2026-12-11"), Ok(String::from("2026-12-11")));
    assert_eq!(["not a day", "2026-13-41", "2026-12-11T00:00:00Z"].map(shown), [refused(), refused(), refused()]);
}
