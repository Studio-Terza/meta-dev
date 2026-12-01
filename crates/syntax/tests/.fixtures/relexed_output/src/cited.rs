#[derive(serde::Serialize)]
pub struct Cited(String);

#[derive(Serialize, Deserialize)]
pub struct Written {
    project: String,
    detail: u32,
}

#[derive(Deserialize)]
pub struct Heard(String);

#[derive(Serialize)]
pub struct Asked(String);

#[derive(Serialize)]
pub struct Spoken<'text>(&'text str);

impl Checked for Asked {
    fn checked(text: &String) -> Option<&String> {
        Cite::read(text).map(|_cite| text)
    }
}

impl<'text> Grammar<'text> for Spoken<'text> {
    fn read(text: &'text str) -> Option<Spoken<'text>> {
        Some(Spoken(text))
    }
}

impl Checked for Cited {
    fn checked(text: &String) -> Option<&String> {
        Whole::exactly(text).map(|[_cite]: [Cite; 1]| text)
    }
}

impl Written {
    pub fn read(text: &str) -> Written {
        Toml::read(text)
    }
}

impl Heard {
    pub fn cited(&self) -> Vec<Cite> {
        Cite::lexer(&self.0).collect()
    }
}
