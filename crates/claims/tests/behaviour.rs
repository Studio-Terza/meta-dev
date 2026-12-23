use claims::{
    Along, Anchor, Claim, Grain, Item, Kin, Kind, Known, Line, Mark, ModulePath, Named, Reach, Relation, Seen,
    Standard, Step, Trim, Writing,
};
use file_ports::{Location, Text};
use number_ports::Ordinal;
use test_failure::{Failed, Passed};
use toml_derive::Configured;
use toml_ports::Configured;

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("items.toml")]
struct Items {
    told: Vec<Told>,
    along: Pathed,
    housed: Housed,
    below: Below,
    packaged: Packaged,
    preluded: Preluded,
    modules: Modules,
    standard: Standing,
    names: Names,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct Written {
    krate: Text,
    steps: Vec<Stepped>,
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Stepped {
    Module(Text),
    Type(Text),
    Term(Text),
    Marked(Mark),
    Spot(Ordinal),
}

#[derive(Debug, serde::Deserialize)]
struct Told {
    said: Text,
    last: Text,
    item: Written,
    mark: Option<Mark>,
    shaping: Option<Text>,
    marks: Vec<Mark>,
    inside: Vec<Text>,
    whole: Vec<Text>,
    rooted: Vec<Text>,
    unmarked: Vec<Stepped>,
    declared: Vec<Stepped>,
    crated: Vec<Stepped>,
}

#[derive(Debug, serde::Deserialize)]
struct Pathed {
    item: Written,
    above: Vec<Vec<Text>>,
    within: Vec<Vec<Text>>,
    apart: Vec<Vec<Text>>,
}

#[derive(Debug, serde::Deserialize)]
struct Housed {
    item: Written,
    home: Written,
    moved: Written,
}

#[derive(Debug, serde::Deserialize)]
struct Below {
    item: Written,
    path: Vec<Text>,
    found: Written,
}

#[derive(Debug, serde::Deserialize)]
struct Packaged {
    name: Text,
    item: Written,
}

#[derive(Debug, serde::Deserialize)]
struct Preluded {
    step: Stepped,
    item: Written,
}

#[derive(Debug, serde::Deserialize)]
struct Modules {
    krate: Text,
    shown: Location,
    child: Text,
    root: Written,
    own: Written,
}

#[derive(Debug, serde::Deserialize)]
struct Standing {
    primitive: Written,
    imported: Written,
    preluded: Written,
}

#[derive(Debug, serde::Deserialize)]
struct Names {
    known: Text,
    unknown: Text,
}

impl From<&Stepped> for Step {
    fn from(stepped: &Stepped) -> Step {
        match stepped {
            Stepped::Module(name) => Step::of(Kind::Module, &Named::told(name)),
            Stepped::Type(name) => Step::of(Kind::Type, &Named::told(name)),
            Stepped::Term(name) => Step::of(Kind::Term, &Named::told(name)),
            Stepped::Marked(mark) => Step::Marked(*mark),
            Stepped::Spot(at) => Step::Spot(*at),
        }
    }
}

impl From<&Written> for Item {
    fn from(written: &Written) -> Item {
        Item::krate(Named::told(&written.krate)).stepping(written.steps.iter().map(Step::from))
    }
}

impl Written {
    fn keeping(&self, steps: &[Stepped]) -> Item {
        Item::from(&Written { krate: self.krate.clone(), steps: steps.to_vec() })
    }

    fn named(path: &[Text]) -> Vec<Named> {
        path.iter().map(Named::told).collect()
    }
}

#[test]
fn an_item_says_what_it_is_from_the_steps_that_reach_it() -> Result<Passed, Failed> {
    Passed::all(Items::configured()?.told.iter().map(|told| {
        let item = Item::from(&told.item);
        Passed::all([
            Passed::equal(&Text::from(&item), &told.said),
            Passed::equal(&Text::from(&Named::from(&item)), &told.last),
            Passed::equal(&item.mark(), &told.mark),
            Passed::equal(&item.shaping().map(Text::told), &told.shaping),
            Passed::equal(&item.marks(), &told.marks),
            Passed::equal(&item.inside(), &Written::named(&told.inside)),
            Passed::equal(&item.spelled(Grain::Whole), &Written::named(&told.whole)),
            Passed::equal(&item.spelled(Grain::Rooted), &Written::named(&told.rooted)),
            Passed::equal(&item.steps().len(), &told.item.steps.len()),
        ])
    }))
}

#[test]
fn an_item_is_trimmed_to_the_declaration_the_unmarked_part_or_the_root_it_lies_in() -> Result<Passed, Failed> {
    Passed::all(Items::configured()?.told.iter().map(|told| {
        let item = Item::from(&told.item);
        Passed::all([
            Passed::equal(&item.trimmed(Trim::Unmarked), &told.item.keeping(&told.unmarked)),
            Passed::equal(&item.trimmed(Trim::Declared), &told.item.keeping(&told.declared)),
            Passed::equal(&item.crated(Grain::Rooted), &told.item.keeping(&told.crated)),
            Passed::equal(&item.crated(Grain::Whole), &told.item.keeping(&[])),
        ])
    }))
}

#[test]
fn an_item_lies_within_the_paths_that_lead_to_it_and_above_the_paths_that_go_deeper() -> Result<Passed, Failed> {
    let Pathed { item: written, above, within, apart } = Items::configured()?.along;
    let item = Item::from(&written);
    let lying = |paths: &[Vec<Text>], along: Along| {
        Passed::all(paths.iter().map(|path| Passed::equal(&item.along(&Written::named(path)), &along)))
    };
    Passed::all([lying(&above, Along::Above), lying(&within, Along::Within), lying(&apart, Along::Apart)])
}

#[test]
fn an_item_is_kin_to_the_items_of_its_own_crate_only() -> Result<Passed, Failed> {
    let housed = Items::configured()?.housed;
    let [item, home, moved] = [&housed.item, &housed.home, &housed.moved].map(Item::from);
    Passed::all([
        Passed::equal(&home.kin(&moved), &Kin::Own),
        Passed::equal(&home.kin(&item), &Kin::Foreign),
        Passed::equal(&home.node(Trim::Declared).kin(moved.node(Trim::Declared)), &Kin::Own),
        Passed::equal(&home.node(Trim::Declared).kin(item.node(Trim::Declared)), &Kin::Foreign),
        Passed::equal(&item.node(Trim::Declared).kind(), &Kind::Type),
        Passed::equal(&item.housed(&home), &moved),
    ])
}

#[test]
fn an_item_is_reached_from_a_crate_a_package_or_the_prelude() -> Result<Passed, Failed> {
    let Items { below, packaged, preluded, .. } = Items::configured()?;
    let second = Ordinal::default().next();
    let parameter = Item::parameter(second);
    Passed::all([
        Passed::equal(
            &Item::from(&below.item).below(Kind::Type, &Written::named(&below.path)),
            &Item::from(&below.found),
        ),
        Passed::equal(&Item::packaged(&packaged.name), &Item::from(&packaged.item)),
        Passed::equal(&Item::preluded(Step::from(&preluded.step)), &Item::from(&preluded.item)),
        Passed::equal(&parameter.kind(), &Kind::Local),
        Passed::equal(&Text::from(&parameter), &Text::told(&second)),
    ])
}

#[test]
fn a_module_is_exported_when_every_module_around_it_is_and_only_then_exports_what_it_holds() -> Result<Passed, Failed> {
    let modules = Items::configured()?.modules;
    let [root, own] = [&modules.root, &modules.own].map(Item::from);
    let outer = ModulePath::rooted(&Item::krate(Named::told(&modules.krate)), &modules.shown);
    let below = |above: &ModulePath, reach: Reach| above.child(&Named::told(&modules.child), reach);
    let [open, shut] = [Reach::Exported, Reach::Internal].map(|reach| below(&outer, reach));
    let line = Line::default();
    let exported = Claim::new(root.clone(), Relation::Exports, own.clone(), line);
    Passed::all([
        Passed::equal(&(&outer.root, &outer.own, outer.reach), &(&root, &root, Reach::Exported)),
        Passed::equal(&(&open.root, &open.own, open.reach), &(&root, &own, Reach::Exported)),
        Passed::equal(&shut.reach, &Reach::Internal),
        Passed::equal(&below(&shut, Reach::Exported).reach, &Reach::Internal),
        Passed::equal(&Reach::Exported.exporting(&root, &own, line), &Some(exported)),
        Passed::equal(&Reach::Internal.exporting(&root, &own, line), &None),
    ])
}

#[test]
fn a_relation_that_is_written_somewhere_keeps_where_and_the_others_have_no_place() -> Result<Passed, Failed> {
    let written = Anchor::Written { writing: Writing::Below, opened: Ordinal::default() };
    let anchored = [Relation::Names, Relation::Binds, Relation::Implements];
    let bare = [Relation::Declares, Relation::Exports, Relation::Holds];
    let moved = anchored.map(|relation| Passed::equal(&relation(Anchor::Known).anchoring(written), &relation(written)));
    let placed = anchored.map(|relation| Passed::equal(&relation(written).anchor(), &Some(written)));
    let kept = bare.map(|relation| Passed::equal(&relation.anchoring(written), &relation));
    let placeless = bare.map(|relation| Passed::equal(&relation.anchor(), &None));
    Passed::all(moved.into_iter().chain(placed).chain(kept).chain(placeless))
}

#[test]
fn a_standard_type_is_found_where_the_standard_library_keeps_it() -> Result<Passed, Failed> {
    let Standing { primitive, imported, preluded } = Items::configured()?.standard;
    let kept = [
        (Standard::Str, primitive, Seen::Primitive),
        (Standard::Process, imported, Seen::Imported),
        (Standard::Optional, preluded, Seen::Preluded),
    ];
    Passed::all(kept.map(|(standard, written, seen)| {
        Passed::equal(&(standard.item(Kind::Type), standard.seen()), &(Item::from(&written), seen))
    }))
}

#[test]
fn a_name_is_known_only_when_the_vocabulary_holds_it() -> Result<Passed, Failed> {
    let Names { known, unknown } = Items::configured()?.names;
    let found = [&known, &unknown].map(|name| Named::told(name).known());
    Passed::all([
        Passed::equal(&found, &[Some(Known::CfgAttr), None]),
        Passed::equal(&Location::from(&Named::told(&known)), &Location::from(&known)),
    ])
}
