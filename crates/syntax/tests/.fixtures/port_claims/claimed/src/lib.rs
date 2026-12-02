use std::io::{self, Read};

#[derive(Request)]
#[request(program = "gh", words("auth"), answer = ran)]
pub struct Auth;

impl Status {
    const PROGRAM: &'static str = "git";
}

#[derive(Request)]
#[request(program = Status::PROGRAM, words("status"), answer = ran)]
pub struct Status;

#[derive(Protocol)]
#[protocol(name = "text-format")]
pub struct Text(serde_json::Value);

impl Text {
    pub fn heard() -> Text { Text(io::stdin().bytes().count().into()) }
}
