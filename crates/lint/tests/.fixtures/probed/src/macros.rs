struct Spoken;

impl Spoken {
    fn listed(&self) -> Kept {
        json!({ "key": 7, "other": [true, { "deep": self.told("text") }] })
    }

    fn chosen(&self) -> Kept {
        select! {
            got = first() => { self.keep("text") }
            _ = later(9) => String::new(),
        }
    }

    fn started(&self) -> Kept {
        select! {
            _ = later() => std::process::Command::new("held"),
        }
    }

    fn gated(&self) -> Kept {
        select! {
            _ = later() => shown!(cfg!(unix)),
        }
    }
}
