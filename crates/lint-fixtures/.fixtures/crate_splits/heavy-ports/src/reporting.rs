use crate::judging::Judged;

trait Reporting {
    fn reported(&self) -> Judged;
}
