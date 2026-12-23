use std::sync::{Arc, Mutex};
use std::{fmt, panic, thread};

use invariants::{Holding, Ignoring, Rejoined, Unpoisoned};

#[derive(thiserror::Error, Debug)]
enum Invariant {
    #[error("the count is positive")]
    Positive,
    #[error("the count numbers a thing")]
    Numbered,
}

#[derive(thiserror::Error, Debug)]
enum Ignored {
    #[error("a count of nothing numbers nothing")]
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Number {
    One,
    Two,
}

#[derive(Debug)]
struct Unnumbered;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Panicked(String);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Ended {
    Gave(Number),
    Broke(Panicked),
    Silent,
}

struct Caught(Arc<Mutex<Option<Panicked>>>);

impl Caught {
    fn heard() -> Caught {
        let heard: Arc<Mutex<Option<Panicked>>> = Arc::default();
        let kept = Arc::clone(&heard);
        panic::set_hook(Box::new(move |panicked| {
            *kept.lock().unpoisoned() = panicked.payload_as_str().map(|said| Panicked(said.to_owned()));
        }));
        Caught(heard)
    }

    fn said(&self, outcome: thread::Result<Number>) -> Ended {
        match outcome {
            Ok(value) => Ended::Gave(value),
            Err(_panicked) => self.0.lock().unpoisoned().take().map_or(Ended::Silent, Ended::Broke),
        }
    }
}

impl Ended {
    fn broke(said: impl fmt::Display) -> Ended {
        Ended::Broke(Panicked(said.to_string()))
    }
}

#[test]
fn invariants_hold_quietly_and_break_loudly_with_their_text() {
    let caught = Caught::heard();
    let lock = Mutex::new(Number::One);
    let cases: [fn() -> Number; 4] = [
        || Ok::<Number, Unnumbered>(Number::Two).holding(Invariant::Numbered),
        || Err::<Number, Unnumbered>(Unnumbered).holding(Invariant::Numbered),
        || Some(Number::One).holding(Invariant::Positive),
        || None.holding(Invariant::Positive),
    ];
    let said: Vec<Ended> = cases.iter().map(|run| caught.said(panic::catch_unwind(run))).collect();
    assert_eq!(
        said,
        [
            Ended::Gave(Number::Two),
            Ended::broke("broken invariant: the count numbers a thing"),
            Ended::Gave(Number::One),
            Ended::broke("broken invariant: the count is positive"),
        ]
    );
    let poisoning = caught.said(panic::catch_unwind(|| {
        let _held = lock.lock().unpoisoned();
        None.holding(Invariant::Positive)
    }));
    let poisoned = caught.said(panic::catch_unwind(|| *lock.lock().unpoisoned()));
    let joined = caught.said(panic::catch_unwind(|| thread::spawn(|| Number::Two).join().rejoined()));
    let carried =
        caught.said(panic::catch_unwind(|| thread::spawn(|| None.holding(Invariant::Numbered)).join().rejoined()));
    assert_eq!(
        [poisoning, poisoned, joined, carried],
        [
            Ended::broke("broken invariant: the count is positive"),
            Ended::broke(
                "broken invariant: no thread panics while it holds a lock, so no lock is poisoned; were one, its state may be half-written",
            ),
            Ended::Gave(Number::Two),
            Ended::broke("broken invariant: the count numbers a thing"),
        ]
    );
    let ignored = [Err(Unnumbered), Ok(Number::Two)].map(|read| read.ignoring(Ignored::Nothing));
    assert_eq!(ignored, [None, Some(Number::Two)]);
}
