use std::collections::{BTreeMap, BTreeSet};

use console_ports::{Answer, Argument, Exit, Shown as Printed};
use failure_derive::Embedded;
use file_ports::{Joint, Location, Renaming, Text};
use lint::{Judged, Lint, Root, Shown};
use test_failure::{Embedded, Failed, Passed, Tree};
use thread_ports::Spread;
use variant_ports::Enumerated;
use workspace::Holding;

#[derive(Embedded)]
#[embedded("../.fixtures")]
struct Fixtures;

#[derive(Embedded)]
#[embedded("../goldens")]
struct Goldens;

#[derive(strum::Display, Clone, Copy, Debug)]
enum Kept {
    #[strum(to_string = "../.fixtures")]
    Fixtures,
    #[strum(to_string = "../goldens")]
    Goldens,
    #[strum(to_string = "txt")]
    Golden,
}

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
enum Asked {
    Smells,
    #[strum(to_string = "smells=test")]
    Sealed,
    Families,
    Queries,
}

#[derive(derive_more::Display, Debug)]
#[display("--{_0}")]
struct Flagged(Asked);

#[derive(derive_more::Display, Debug)]
#[display("{code:?}\n--- out\n{shown}--- err\n{complaint}")]
struct Said {
    code: Exit,
    shown: Printed,
    complaint: Text,
}

#[derive(Debug)]
pub struct LintFixtures {
    holding: Holding,
    fixtures: Tree,
    goldens: Tree,
}

impl LintFixtures {
    pub fn checked() -> Result<Passed, Failed> {
        let fixtures = Fixtures::tree();
        let texts: BTreeMap<Location, Text> = fixtures.held().map(|held| (held.path, held.text)).collect();
        let suite = LintFixtures { holding: Holding::from(texts), fixtures, goldens: Goldens::tree() };
        let cases =
            Asked::every().into_iter().flat_map(|asked| suite.cases(asked).into_iter().map(move |case| (asked, case)));
        let checks = cases.collect::<Vec<(Asked, Location)>>().spread(|(asked, case)| {
            let named = asked.recorded().join(&case);
            let golden = named.renamed(&Renaming::AddedExtension(Text::told(&Kept::Golden)));
            suite.goldens.golden(&golden).checked(suite.said(asked, &Location::from(Kept::Fixtures).join(&case)))
        });
        Passed::all(checks)
    }

    fn cases(&self, asked: Asked) -> BTreeSet<Location> {
        let inside = |whole: &Location, directory: &Location| whole.strip_prefix(directory).into_iter().next();
        let folders = self.fixtures.folders(&Kept::Fixtures.into());
        let named = folders.iter().filter_map(|folder| inside(folder, &Kept::Fixtures.into()));
        let recorded = self.goldens.held().filter_map(|golden| inside(&golden.path, &asked.recorded()));
        let unended = recorded.map(|golden| golden.renamed(&Renaming::Extension(Text::default())));
        match asked {
            Asked::Smells => named.chain(unended).collect(),
            Asked::Sealed | Asked::Families | Asked::Queries => unended.collect(),
        }
    }

    fn said(&self, asked: Asked, fixture: &Location) -> Text {
        match asked {
            Asked::Queries => {
                let judged = Judged::read(&self.holding, fixture, &[Location::default()], Shown::Gate);
                Joint::Lines.joining(judged.queries())
            }
            Asked::Smells | Asked::Sealed | Asked::Families => {
                let lint = Lint::from_args(&[Argument::from(&Text::told(&Flagged(asked)))]);
                let told = lint.told(&self.holding, &Root::new(fixture.clone()));
                let Answer { shown, complaint, code } = Answer::from(told.map(Answer::from));
                Text::told(&Said { code, shown, complaint })
            }
        }
    }
}

impl Asked {
    fn recorded(self) -> Location {
        Location::from(Kept::Goldens).join(Text::told(&self).as_ref())
    }
}

impl From<Kept> for Location {
    fn from(kept: Kept) -> Location {
        Location::from(&Text::told(&kept))
    }
}
