pub mod nested;
mod flat;
mod inline {
    mod deep;
    mod beside;
}
mod placed;
#[cfg(test)]
mod checks;
mod again;
#[cfg(test)]
mod inline_tests {
    #[test]
    fn inline() {}
}
