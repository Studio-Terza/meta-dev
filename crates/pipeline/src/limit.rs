use super::measure::Measure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Within,
    Warned,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit<Measured: PartialOrd> {
    warn: Measured,
    block: Measured,
}

impl<Measured: PartialOrd + Copy> Limit<Measured> {
    pub const fn at(most: Measured) -> Limit<Measured> {
        Limit { warn: most, block: most }
    }

    pub const fn warned(warn: Measured, block: Measured) -> Limit<Measured> {
        Limit { warn, block }
    }

    pub fn judged(&self, measured: &Measured) -> Verdict {
        if *measured > self.block {
            Verdict::Over
        } else if *measured > self.warn {
            Verdict::Warned
        } else {
            Verdict::Within
        }
    }

    pub fn sliced<Item>(&self, items: impl IntoIterator<Item = Weighed<Item, Measured>>) -> Vec<Vec<Item>>
    where
        Measured: Measure,
    {
        let slices = items.into_iter().fold(Vec::new(), |slices, weighed| self.added(slices, weighed));
        slices.into_iter().map(|slice| slice.item).collect()
    }

    fn added<Item>(
        &self,
        mut slices: Vec<Weighed<Vec<Item>, Measured>>,
        weighed: Weighed<Item, Measured>,
    ) -> Vec<Weighed<Vec<Item>, Measured>>
    where
        Measured: Measure,
    {
        let Weighed { item, measure } = weighed;
        let opened = Weighed { item: vec![item], measure };
        match slices.pop() {
            Some(last) => {
                let joined = last.measure.joined(measure);
                let kept = match self.judged(&joined) {
                    Verdict::Within | Verdict::Warned => {
                        vec![Weighed { item: last.item.joined(opened.item), measure: joined }]
                    }
                    Verdict::Over => vec![last, opened],
                };
                slices.into_iter().chain(kept).collect()
            }
            None => vec![opened],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weighed<Item, Measured> {
    pub item: Item,
    pub measure: Measured,
}
