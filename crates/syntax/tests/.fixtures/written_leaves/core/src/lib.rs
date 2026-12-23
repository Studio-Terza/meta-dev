use word_ports::Word;

const LIMIT: Word = Word::LONGEST;

static NAMED: Word = Word::LONGEST;

trait Bounded {
    const MOST: Word;
}

#[derive(Default, strum::Display)]
#[strum(serialize_all = "lowercase")]
enum Told {
    #[default]
    #[strum(to_string = "every word was read")]
    Read,
    Unread,
}

struct Report {
    words: Vec<Word>,
}

impl Bounded for Report {
    const MOST: Word = Word::LONGEST;
}

impl Report {
    fn titled(&self) -> Word {
        Word::from("report")
    }

    fn formatted(&self) -> Word {
        Word::told(&format_args!("{} words", self.told()))
    }

    fn told(&self) -> Told {
        match self.words.is_empty() {
            true => Told::Unread,
            false => Told::Read,
        }
    }

    fn padded(self) -> Report {
        Report { words: self.words.into_iter().chain(vec![Word::default(); 3]).collect() }
    }

    fn longest(&self) -> Word {
        let lengths: Vec<usize> = self.words.iter().map(Word::length).collect();
        lengths.into_iter().max().unwrap_or(u32::MIN).into()
    }

    fn joined(&self) -> Word {
        Word::told(&self.words.iter().map(Word::said).collect::<String>())
    }

    fn whole(&self) -> Vec<Word> {
        Vec::from_iter(self.words.iter().cloned())
    }

    fn first(&self) -> Option<&Word> {
        match self.words.as_slice() {
            [first, ..] => Some(first),
            [] => None,
        }
    }
}
