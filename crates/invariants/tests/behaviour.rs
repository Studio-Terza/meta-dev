use std::sync::{Arc, Mutex};
use std::{fmt, panic, thread};

use console_ports::Shown;
use invariants::{Ignoring, Rejoined, Unpoisoned, ignored, invariant, invariants};
use newtype_derive::Newtype;
use number_ports::{Count, Ordinal};
use pipeline::Measure;

invariants! {
    enum Invariant {
        Positive => "the count is positive",
        Numbered => "the count numbers a thing",
    }
}

ignored! {
    enum Ignored {
        Nothing => "a count of nothing numbers nothing",
    }
}

const POISONED: &str =
    "no thread panics while it holds a lock, so no lock is poisoned; were one, its state may be half-written";

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Panicked(Shown);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Ended {
    Gave(Count),
    Broke(Panicked),
    Silent,
}

struct Caught(Arc<Mutex<Vec<Panicked>>>);

impl Caught {
    fn heard() -> Caught {
        let heard: Arc<Mutex<Vec<Panicked>>> = Arc::default();
        let kept = Arc::clone(&heard);
        panic::set_hook(Box::new(move |panicked| {
            let said = panicked.payload_as_str().map(|said| Panicked(Shown::said(said)));
            kept.lock().unpoisoned().joining(Vec::from_iter(said));
        }));
        Caught(heard)
    }

    fn numbered(count: Count) -> Count {
        match Ordinal::try_from(count) {
            Ok(last) => Count::from(last),
            Err(unnumbered) => invariant!(broken Invariant::Numbered, unnumbered),
        }
    }

    fn said(&self, outcome: thread::Result<Count>) -> Ended {
        match outcome {
            Ok(value) => Ended::Gave(value),
            Err(_panicked) => self.0.lock().unpoisoned().pop().map_or(Ended::Silent, Ended::Broke),
        }
    }
}

impl Ended {
    fn broke(said: impl fmt::Display) -> Ended {
        Ended::Broke(Panicked(Shown::said(said)))
    }
}

#[test]
fn invariants_hold_quietly_and_break_loudly_with_their_text_and_detail() {
    let caught = Caught::heard();
    let lock = Mutex::new(Count::new(7));
    let numbered = |count| Count::from(invariant!(holding Ordinal::try_from(count), Invariant::Numbered));
    let cases: [fn() -> Count; 4] = [
        || Caught::numbered(Count::new(30)),
        || Caught::numbered(Count::new(0)),
        || Count::from(invariant!(holding Ordinal::try_from(Count::new(0)), Invariant::Numbered)),
        || Count::from(invariant!(holding Ordinal::try_from(Count::new(0)), Invariant::Numbered, detailed)),
    ];
    let said: Vec<Ended> = cases.iter().map(|run| caught.said(panic::catch_unwind(run))).collect();
    let detailed = "broken invariant: the count numbers a thing: not a number in range";
    assert_eq!(
        said,
        [
            Ended::Gave(Count::new(30)),
            Ended::broke(detailed),
            Ended::broke("broken invariant: the count numbers a thing"),
            Ended::broke(detailed),
        ]
    );
    let checked = [2_u8 > 1, 1_u8 > 2].map(|holds| {
        caught.said(panic::catch_unwind(|| {
            invariant!(holds, Invariant::Positive);
            Count::new(1)
        }))
    });
    assert_eq!(checked, [Ended::Gave(Count::new(1)), Ended::broke("broken invariant: the count is positive")]);
    let held = caught.said(panic::catch_unwind(|| numbered(Count::new(30))));
    let poisoning = caught.said(panic::catch_unwind(|| {
        let _held = lock.lock().unpoisoned();
        invariant!(broken Invariant::Positive)
    }));
    let poisoned = caught.said(panic::catch_unwind(|| *lock.lock().unpoisoned()));
    let joined = caught.said(panic::catch_unwind(|| thread::spawn(|| Count::new(5)).join().rejoined()));
    let carried =
        caught.said(panic::catch_unwind(|| thread::spawn(|| invariant!(broken Invariant::Numbered)).join().rejoined()));
    assert_eq!(
        [held, poisoning, poisoned, joined, carried],
        [
            Ended::Gave(Count::new(30)),
            Ended::broke("broken invariant: the count is positive"),
            Ended::broke(format_args!("broken invariant: {POISONED}")),
            Ended::Gave(Count::new(5)),
            Ended::broke("broken invariant: the count numbers a thing"),
        ]
    );
    assert_eq!(
        [0, 30].map(|count| Ordinal::try_from(Count::new(count)).ignoring(Ignored::Nothing).map(Count::from)),
        [None, Some(Count::new(30))]
    );
    assert_eq!(Shown::said(Ignored::Nothing), Shown::said("a count of nothing numbers nothing"));
}
