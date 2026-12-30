#![no_std]

pub trait Edge {
    type Next;
    fn take(self) -> Self::Next;
}

pub struct Typed;
pub struct Judged;
pub struct Acted;

pub struct Asked;
pub struct Answered;
pub struct Retried;

impl Typed {
    pub fn trimmed(self) -> Typed {
        loop {}
    }
}

impl Edge for Typed {
    type Next = Judged;
    fn take(self) -> Judged {
        loop {}
    }
}

impl Edge for Judged {
    type Next = Result<Acted, Asked>;
    fn take(self) -> Result<Acted, Asked> {
        loop {}
    }
}

impl Edge for Asked {
    type Next = Answered;
    fn take(self) -> Answered {
        loop {}
    }
}

impl Edge for Answered {
    type Next = Option<Retried>;
    fn take(self) -> Option<Retried> {
        loop {}
    }
}

impl Edge for Retried {
    type Next = Asked;
    fn take(self) -> Asked {
        loop {}
    }
}
