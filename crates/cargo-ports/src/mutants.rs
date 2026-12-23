use file_ports::{Location, Part, Text};
use machine::{File, Spawn};
use number_ports::Count;

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "kebab-case")]
pub enum Bearing {
    Gate,
    Sweep,
}

#[derive(Debug)]
pub struct Mutants {
    pub bearing: Bearing,
    pub output: Text,
    pub package: Text,
    pub slice: Count,
    pub slices: Count,
}

impl From<Mutants> for Spawn {
    fn from(Mutants { bearing, output, package, slice, slices }: Mutants) -> Spawn {
        let fixed = ["mutants", "--colors", "never", "--no-shuffle", "--sharding", "round-robin"].map(Text::from);
        let told = [
            Text::from("--output"),
            output,
            Text::from("--shard"),
            Text::told(&format_args!("{slice}/{slices}")),
            Text::from("--package"),
            package.clone(),
            Text::from("--test-package"),
            package,
        ];
        let borne: &[&str] = match bearing {
            Bearing::Gate => &["--iterate"],
            Bearing::Sweep => &["--", "--no-fail-fast"],
        };
        Spawn {
            program: Text::from("cargo"),
            arguments: fixed.into_iter().chain(told).chain(borne.iter().copied().map(Text::from)).collect(),
            directory: File::new(Location::from(Part::Current)),
        }
    }
}
