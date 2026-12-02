use std::io::{self, Read};

#[derive(Request)]
#[request(program = "gh", words("auth"), answer = ran)]
pub struct Auth;

#[derive(Protocol)]
#[protocol(name = "text-format")]
pub struct Text(serde_json::Value);

impl Text {
    pub fn heard() -> Text { Text(io::stdin().bytes().count().into()) }
}
