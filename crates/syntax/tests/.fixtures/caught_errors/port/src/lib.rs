struct Caught;

impl Caught {
    fn answered(held: Result<Caught, Foreign>) -> Option<Caught> {
        match held {
            Ok(caught) => Some(caught),
            Err(_) => None,
        }
    }
}
