pub struct Tool;

impl Tool {
    pub fn run(&self) -> usize {
        let mut counted = 0;
        loop {
            counted += 1;
            if counted > 2 {
                return counted;
            }
        }
    }
}
