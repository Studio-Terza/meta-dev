struct Caught;

impl Caught {
    fn matched(held: Result<Caught, Caught>) -> Caught {
        match held {
            Ok(caught) => caught,
            Err(caught) => caught,
        }
    }

    fn diverged(held: Result<Caught, Caught>) -> Option<Caught> {
        let Ok(caught) = held else { return None };
        Some(caught)
    }

    fn nested(held: Option<Result<Caught, Caught>>) -> Option<Caught> {
        match held {
            Some(Result::Err(caught)) => Some(caught),
            _ => None,
        }
    }

    fn asked(held: &Result<Caught, Caught>) -> Caught {
        Caught::of(matches!(held, Err(_)))
    }

    fn sure(held: Result<Caught, Infallible>) -> Caught {
        let Ok(caught) = held;
        caught
    }

    fn passed(held: Result<Caught, Caught>) -> Result<Option<Caught>, Caught> {
        Ok(Some(held?))
    }
}
