use std::sync::{Arc, Mutex};
use std::{fmt, panic, thread};

use console_ports::Shown;
use invariants::{Holding, Ignoring, Rejoined, Unpoisoned, ignored, invariants};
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
        Count::from(Ordinal::try_from(count).holding(Invariant::Numbered))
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
fn invariants_hold_quietly_and_break_loudly_with_their_text() {
    let caught = Caught::heard();
    let lock = Mutex::new(Count::new(7));
    let cases: [fn() -> Count; 4] = [
        || Caught::numbered(Count::new(30)),
        || Caught::numbered(Count::new(0)),
        || Some(Count::new(4)).holding(Invariant::Positive),
        || None.holding(Invariant::Positive),
    ];
    let said: Vec<Ended> = cases.iter().map(|run| caught.said(panic::catch_unwind(run))).collect();
    assert_eq!(
        said,
        [
            Ended::Gave(Count::new(30)),
            Ended::broke("broken invariant: the count numbers a thing"),
            Ended::Gave(Count::new(4)),
            Ended::broke("broken invariant: the count is positive"),
        ]
    );
    let poisoning = caught.said(panic::catch_unwind(|| {
        let _held = lock.lock().unpoisoned();
        None.holding(Invariant::Positive)
    }));
    let poisoned = caught.said(panic::catch_unwind(|| *lock.lock().unpoisoned()));
    let joined = caught.said(panic::catch_unwind(|| thread::spawn(|| Count::new(5)).join().rejoined()));
    let carried =
        caught.said(panic::catch_unwind(|| thread::spawn(|| None.holding(Invariant::Numbered)).join().rejoined()));
    assert_eq!(
        [poisoning, poisoned, joined, carried],
        [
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
