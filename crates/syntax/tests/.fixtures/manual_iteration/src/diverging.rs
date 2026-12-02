fn f(items: Option<u8>, other: Vec<u8>) -> u8 {
    let mut value = items else {
        return other.iter().count();
    };
    value
}
