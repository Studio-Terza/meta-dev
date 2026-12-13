pub struct Inner;

impl Inner {
    pub fn ran(&self) -> usize {
        let mut ran = 0;
        loop {
            ran += 1;
            if ran > 2 {
                return ran;
            }
        }
    }
}
