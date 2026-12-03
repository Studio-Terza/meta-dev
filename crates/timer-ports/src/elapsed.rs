use std::time::Duration;

pipeline::measured! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Elapsed(Duration);
}

impl From<Duration> for Elapsed {
    fn from(span: Duration) -> Elapsed {
        Elapsed(span)
    }
}

impl From<Elapsed> for Duration {
    fn from(span: Elapsed) -> Duration {
        span.0
    }
}
