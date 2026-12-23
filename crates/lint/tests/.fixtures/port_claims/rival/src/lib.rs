#[derive(Request)]
#[request(program = "gh", words("pr"), answer = ran)]
pub struct Pulls(serde_json::Value, git::Repository);

impl Pulls {
    pub fn heard(repository: git::Repository) -> Pulls { Pulls(std::io::empty().bytes().count().into(), repository) }

    pub fn serialized(&self) -> serde::Serialized { serde::Serialized }
}
