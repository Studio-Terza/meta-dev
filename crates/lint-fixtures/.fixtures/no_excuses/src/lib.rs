#![allow(dead_code)]

#[derive(Debug)]
#[expect(missing_docs, reason = "a reason excuses nothing")]
struct Kept;

struct Written;

impl Kept {
    #[mutants::skip]
    fn unmutated(self) -> Written {
        Written
    }
}

#[rustfmt::skip]
struct Unformatted;

impl Unformatted {
    #[must_use]
    fn kept(self) -> Kept {
        #[allow(unused_variables)]
        let written = Kept.unmutated();
        Kept
    }
}

macro_rules! excused {
    () => {
        #[allow(unused)]
        struct Emitted;
    };
}

excused!();
