pub struct Tool;

impl Tool {
    pub fn run(&self) -> usize {
        let mut ran = 0;
        loop {
            ran += 1;
            if ran > 1 {
                return ran;
            }
        }
    }
}
