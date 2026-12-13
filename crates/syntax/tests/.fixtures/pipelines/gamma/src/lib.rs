pub struct Excluded;

impl Excluded {
    pub fn loop_that_no_lint_reads(&self) -> usize {
        let mut counted = 0;
        loop {
            counted += 1;
            if counted > 2 {
                return counted;
            }
        }
    }
}
