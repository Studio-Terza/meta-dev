use corpus::Token;

test_failure::round_trips! {
    spelled Token => "[a-z]{1,8}";
    spelt Prose => "[a-z]{1,8}";
}
