pub struct Count(u32);

pub struct Label(Count);

pub struct Shelf {
    stock: Vec<Label>,
    counted: Count,
}

pub enum Aisle {
    Open(Label),
    Shut(Count),
}

impl Label {
    pub fn counted(&self) -> &Count {
        &self.0
    }

    pub fn labelled(&self) -> Label {
        Label(Count(0))
    }
}

impl Shelf {
    pub fn stock(&self) -> &Vec<Label> {
        &self.stock
    }

    pub fn counted(self) -> Count {
        self.counted
    }

    pub fn counts(&self) -> Vec<Count> {
        Vec::new()
    }

    pub fn labelled(&self) -> impl Iterator<Item = &Label> {
        self.stock.iter()
    }
}

impl Aisle {
    pub fn counted(&self) -> Count {
        Count(0)
    }
}

impl AsRef<Count> for Label {
    fn as_ref(&self) -> &Count {
        &self.0
    }
}
