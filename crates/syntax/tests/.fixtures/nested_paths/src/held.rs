pub struct Held;

impl Held {
    pub fn counted(&self) -> usize {
        let mut counted = 0;
        loop {
            counted += 1;
            if counted > 1 {
                return counted;
            }
        }
    }
}
