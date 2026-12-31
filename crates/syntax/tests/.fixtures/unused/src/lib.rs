extern crate self as unused;

mod parts;

pub use parts::{Exported, Kept, Looped, Whole};

#[macro_export]
macro_rules! unheld {
    () => {
        $crate::unheld!()
    };
}

#[derive(Debug, writer::Written)]
struct Running(Whole);

impl Running {
    fn run() -> Whole {
        Running(Whole::given()).0.kept()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _run = Running::run();
    }
}
