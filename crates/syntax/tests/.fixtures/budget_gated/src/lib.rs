pub struct Held;

#[cfg(test)]
mod first {
    #[test]
    fn one() {}

    #[test]
    fn two() {}
}

#[cfg(test)]
mod second {
    #[test]
    fn three() {}

    #[test]
    fn four() {}
}
