pub struct Reading;

impl Reading {
    pub fn witnessed(&self) -> Option<Reading> {
        Some(()).map(|()| Reading)
    }

    pub fn thenned(&self, held: Reading) -> Option<Reading> {
        true.then_some(()).map(|()| held)
    }

    pub fn read(&self) -> Reading {
        Reading
    }
}
