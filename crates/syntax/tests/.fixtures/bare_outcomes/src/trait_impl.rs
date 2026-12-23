pub struct Reader;

pub trait Filling {
    fn fill(&mut self, buf: &mut Vec<u8>);
}

impl Filling for Reader {
    fn fill(&mut self, buf: &mut Vec<u8>) {}
}

impl std::io::Read for Reader {
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> std::io::Result<usize> { Ok(0) }
}
