use file_ports::{Joint, Text};
use grammar::lines::Lines;
use json_ports::{Json, JsonFailure};
use timer_ports::Elapsed;

#[derive(Debug, serde::Deserialize)]
pub struct Unit {
    pub name: Text,
    pub duration: Elapsed,
}

#[derive(derive_more::Display, Clone, Copy, Debug)]
enum Edge {
    #[display("const UNIT_DATA = [")]
    Opening,
    #[display("];")]
    Closing,
}

#[derive(derive_more::Display, Debug)]
#[display("[{_0}]")]
struct Listed(Text);

impl Unit {
    pub fn timed(page: &Text) -> Result<Vec<Unit>, JsonFailure> {
        let [opening, closing] = [Edge::Opening, Edge::Closing].map(|edge| Text::told(&edge));
        let mut data = Lines::from(page).into_iter().skip_while(|line| *line != opening);
        let _opening: Option<Text> = data.next();
        let listed = Listed(Joint::Lines.joining(data.take_while(|line| *line != closing)));
        Json::read(&Text::told(&listed))
    }
}
