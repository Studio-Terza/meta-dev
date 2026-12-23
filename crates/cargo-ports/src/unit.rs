use file_ports::{Joint, Text};
use grammar::lines::Lines;
use json_ports::{Json, JsonFailure};
use timer_ports::Elapsed;

#[derive(Debug, serde::Deserialize)]
pub struct Unit {
    pub name: Text,
    pub duration: Elapsed,
}

impl Unit {
    pub fn timed(page: &Text) -> Result<Vec<Unit>, JsonFailure> {
        let [opening, closing] = ["const UNIT_DATA = [", "];"].map(Text::from);
        let lines = Lines::from(page).into_iter();
        let data = lines.skip_while(|line| *line != opening).skip(1).take_while(|line| *line != closing);
        Json::read(&Text::told(&format_args!("[{}]", Joint::Lines.joining(data))))
    }
}
