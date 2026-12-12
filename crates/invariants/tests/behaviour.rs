use std::fmt;
use std::panic;
use std::sync::{Arc, Mutex};

use console_ports::Shown;
use invariants::{Ignoring, Rejoined, Unpoisoned, ignored, invariant, invariants};
use newtype_derive::Newtype;
use pipeline::Measure;

invariants! {
    enum Invariant {
        Positive => "the count is positive",
        Narrow => "the count fits a byte",
    }
}

ignored! {
    enum Ignored {
        Wide => "a count too wide for a byte is not a byte count",
    }
}

const POISONED: &str =
    "no thread panics while it holds a lock, so no lock is poisoned; were one, its state may be half-written";

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Wide(u16);

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Narrow(u8);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Panicked(Shown);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Ended {
    Gave(Narrow),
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

    fn narrowed(count: Wide) -> Narrow {
        match u8::try_from(count.0) {
            Ok(narrow) => Narrow(narrow),
            Err(wide) => invariant!(broken Invariant::Narrow, wide),
        }
    }

    fn said(&self, outcome: std::thread::Result<Narrow>) -> Ended {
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
    let lock = Mutex::new(Narrow(7));
    let byte = |count| invariant!(holding u8::try_from(count), Invariant::Narrow);
    let cases: [fn() -> Narrow; 4] = [
        || Caught::narrowed(Wide(30)),
        || Caught::narrowed(Wide(300)),
        || Narrow(invariant!(holding u8::try_from(300_u16), Invariant::Narrow)),
        || Narrow(invariant!(holding u8::try_from(300_u16), Invariant::Narrow, detailed)),
    ];
    let said: Vec<Ended> = cases.iter().map(|run| caught.said(panic::catch_unwind(run))).collect();
    let detailed = "broken invariant: the count fits a byte: number too large to fit in target type";
    assert_eq!(
        said,
        [
            Ended::Gave(Narrow(30)),
            Ended::broke(detailed),
            Ended::broke("broken invariant: the count fits a byte"),
            Ended::broke(detailed),
        ]
    );
    let checked = [2_u8 > 1, 1_u8 > 2].map(|holds| {
        caught.said(panic::catch_unwind(|| {
            invariant!(holds, Invariant::Positive);
            Narrow(1)
        }))
    });
    assert_eq!(checked, [Ended::Gave(Narrow(1)), Ended::broke("broken invariant: the count is positive")]);
    let held = caught.said(panic::catch_unwind(|| Narrow(byte(30_u16))));
    let poisoning = caught.said(panic::catch_unwind(|| {
        let _held = lock.lock().unpoisoned();
        invariant!(broken Invariant::Positive)
    }));
    let poisoned = caught.said(panic::catch_unwind(|| *lock.lock().unpoisoned()));
    let joined = caught.said(panic::catch_unwind(|| std::thread::spawn(|| Narrow(5)).join().rejoined()));
    let carried = caught
        .said(panic::catch_unwind(|| std::thread::spawn(|| invariant!(broken Invariant::Narrow)).join().rejoined()));
    assert_eq!(
        [held, poisoning, poisoned, joined, carried],
        [
            Ended::Gave(Narrow(30)),
            Ended::broke("broken invariant: the count is positive"),
            Ended::broke(format_args!("broken invariant: {POISONED}")),
            Ended::Gave(Narrow(5)),
            Ended::broke("broken invariant: the count fits a byte"),
        ]
    );
    assert_eq!(
        [u8::try_from(300_u16).ignoring(Ignored::Wide), u8::try_from(30_u16).ignoring(Ignored::Wide)]
            .map(|fitted| fitted.map(Narrow)),
        [None, Some(Narrow(30))]
    );
    assert_eq!(Shown::said(Ignored::Wide), Shown::said("a count too wide for a byte is not a byte count"));
}
