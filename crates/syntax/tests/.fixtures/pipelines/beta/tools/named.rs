pub struct Named;

impl Named {
    pub fn counted(&self) -> usize {
        let mut counted = 0;
        loop {
            counted += 1;
            if counted > 2 {
                return counted;
            }
        }
    }
}
