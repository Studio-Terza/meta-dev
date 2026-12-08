use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::ops::RangeInclusive;
use std::sync::Arc;

use file_ports::Location;
use newtype::{Newtype, Ours, Serialize};
use pipeline::{Gathered, Measure, Stepping, Walk};

use crate::hooks::{Descent, Hooks};
use crate::lint::Lint;
use crate::model::{Call, Expr, ExprKind, Function, Held, Impl, Name, Path, Signature, Token, Trait, Type, Use};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Shown(Location);

#[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Line(usize);

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Shape(String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
pub(crate) struct Site {
    path: Shown,
    start: Line,
    end: Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, strum::Display, serde::Serialize, Ours)]
#[strum(serialize_all = "lowercase")]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    Stage,
    Interface,
    Foreign,
    Call,
    Chain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin<'path> {
    Standard { module: &'path str, last: &'path str },
    Workspace,
    Foreign,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Piece {
    Mark(String),
    Named(Vec<String>),
}

#[derive(Clone, Debug)]
struct Written {
    kind: Kind,
    unit: String,
    owner: Option<String>,
    generics: Vec<String>,
    signatures: Vec<Vec<Piece>>,
    site: Site,
}

#[derive(Clone, Debug)]
pub(crate) struct Stage {
    kind: Kind,
    unit: String,
    owner: Option<String>,
    generics: Vec<String>,
    signatures: Vec<Vec<Named>>,
    site: Site,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Named {
    Mark(String),
    Resolved(Vec<String>),
    Local(String),
}

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct PipelineFacts(Vec<Stage>);
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Ours)]
pub(crate) struct Family {
    kind: Kind,
    shape: Shape,
    sites: Vec<Site>,
}

pipeline::measured! {
    #[derive(Debug)]
    pub struct Families(Vec<Family>);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Implementing {
    Inherent,
    Trait,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Joint {
    #[default]
    Plain,
    Colon,
    Joined,
    Lifetime,
}

#[derive(Debug, Default)]
struct Levelling {
    pieces: Vec<Piece>,
    joint: Joint,
}

impl Stepping for Levelling {
    type Item = Token;

    fn stepped(self, token: Token) -> Levelling {
        let Levelling { mut pieces, joint } = self;
        let last = pieces.last().cloned();
        let held = |read: Vec<Piece>, next| Levelling { pieces: read, joint: next };
        match (token, joint, last) {
            (Token::Mark(DisjointedPipelines::LIFETIME), _, _) => held(pieces, Joint::Lifetime),
            (Token::Word(_), Joint::Lifetime, _) => held(pieces, Joint::Plain),
            (Token::Mark(DisjointedPipelines::COLON), Joint::Plain, Some(Piece::Named(_))) => {
                held(pieces, Joint::Colon)
            }
            (Token::Mark(DisjointedPipelines::COLON), Joint::Colon, _) => held(pieces, Joint::Joined),
            (Token::Word(word), Joint::Joined, Some(Piece::Named(segments))) => {
                let _held = pieces.pop();
                let named = Piece::Named(segments.into_iter().chain([word.text()]).collect());
                held(pieces.into_iter().chain([named]).collect(), Joint::Plain)
            }
            (Token::Mark(DisjointedPipelines::CLOSE), _, Some(Piece::Mark(open)))
                if open == DisjointedPipelines::OPEN =>
            {
                let _closed = pieces.pop();
                held(pieces, Joint::Plain)
            }
            (Token::Word(word), _, _) => {
                held(pieces.into_iter().chain([Piece::Named(vec![word.text()])]).collect(), Joint::Plain)
            }
            (Token::Mark(mark), _, _) => {
                held(pieces.into_iter().chain([Piece::Mark(mark.to_string())]).collect(), Joint::Plain)
            }
            (Token::Literal(_) | Token::Group(_), _, _) => {
                let nested = Piece::Mark(String::from(DisjointedPipelines::NESTED));
                held(pieces.into_iter().chain([nested]).collect(), Joint::Plain)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    Callee,
    Port,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placed {
    Entry,
    Callable,
}

#[derive(Debug)]
struct Open {
    owner: Option<String>,
    implementing: Implementing,
    generics: Vec<String>,
}

#[derive(Debug)]
struct Interface {
    name: String,
    generics: Vec<String>,
    signatures: Vec<Vec<Piece>>,
}

#[derive(Debug)]
struct Body {
    site: Site,
    calls: Vec<Vec<String>>,
}

#[derive(Debug)]
pub(crate) struct DisjointedPipelines<'file> {
    source: &'file Source,
    uses: BTreeMap<String, Vec<String>>,
    impls: Vec<Open>,
    traits: Vec<Interface>,
    bodies: Vec<Body>,
    written: Gathered<Written>,
}

#[derive(Debug)]
struct Roles<'run> {
    workspace: &'run BTreeSet<String>,
}

impl DisjointedPipelines<'_> {
    const FIXED: [&'static str; 5] = ["test", "proc_macro", "proc_macro_derive", "proc_macro_attribute", "main"];
    const PATH_JOINT: &'static str = "::";
    const LOCAL_ROOTS: [&'static str; 3] = ["crate", "self", "super"];
    const SELF_LEAF: &'static str = "self";
    const MAIN: &'static str = "main";
    const LIFETIME: char = '\'';
    const COLON: char = ':';
    const OPEN: &'static str = "<";
    const CLOSE: char = '>';
    const NESTED: &'static str = "#";
    const LEVEL: &'static str = "|";

    fn site(&self, lines: RangeInclusive<usize>) -> Site {
        Site { path: Shown(Location::clone(self.source.shown())), start: Line(*lines.start()), end: Line(*lines.end()) }
    }

    fn unit(&self, owner: Option<&String>) -> String {
        let module = self.source.module().names().join(DisjointedPipelines::PATH_JOINT);
        let root = self.source.module().crate_root().display().to_string();
        format!("{root}#{module}#{}", owner.cloned().unwrap_or_default())
    }

    fn level(tokens: Vec<Token>) -> Vec<Piece> {
        Walk::stepped(Levelling::default(), tokens).pieces
    }

    fn pieces(ty: Type<'_>) -> Vec<Piece> {
        let levels = ty.tokens().levels().into_iter().map(DisjointedPipelines::level);
        levels
            .flat_map(|level| level.into_iter().chain([Piece::Mark(String::from(DisjointedPipelines::LEVEL))]))
            .collect()
    }

    fn written(signature: Signature<'_>) -> Vec<Piece> {
        let receiver = Piece::Mark(format!("{:?}", signature.receiver()));
        let taken = signature.parameters().flat_map(|parameter| {
            let typed = DisjointedPipelines::pieces(parameter.ty());
            typed.into_iter().chain([Piece::Mark(String::from(","))])
        });
        let output = signature.output().map_or_default(DisjointedPipelines::pieces);
        [receiver, Piece::Mark(String::from("("))]
            .into_iter()
            .chain(taken)
            .chain([Piece::Mark(String::from(")->"))])
            .chain(output)
            .collect()
    }

    fn placed(function: Function<'_>) -> Placed {
        let named = function.signature().name().text();
        let attributed = function
            .attributes()
            .iter()
            .filter_map(|attribute| attribute.path().last())
            .any(|last| DisjointedPipelines::FIXED.contains(&last.name().text().as_str()));
        if attributed || named == DisjointedPipelines::MAIN { Placed::Entry } else { Placed::Callable }
    }

    fn resolved(&self, piece: Piece) -> Named {
        match piece {
            Piece::Mark(mark) => Named::Mark(mark),
            Piece::Named(segments) => {
                let first = segments.first().cloned().unwrap_or_default();
                let imported = self.uses.get(&first);
                match (segments.len(), imported) {
                    (_, _) if DisjointedPipelines::LOCAL_ROOTS.contains(&first.as_str()) => {
                        Named::Local(segments.last().cloned().unwrap_or_default())
                    }
                    (1, None) => Named::Local(first),
                    (_, Some(path)) => Named::Resolved(path.iter().chain(segments.iter().skip(1)).cloned().collect()),
                    (_, None) => {
                        let standard = Roles::PRELUDE.contains(&first.as_str())
                            || Roles::NUMBERS.contains(&first.as_str())
                            || Roles::TEXT.contains(&first.as_str());
                        let typed = first.chars().next().is_some_and(char::is_uppercase);
                        let root = match (standard, typed) {
                            (true, _) => Some(Roles::STD[0]),
                            (false, true) => Some(DisjointedPipelines::LOCAL_ROOTS[0]),
                            (false, false) => None,
                        };
                        Named::Resolved(root.map(str::to_owned).into_iter().chain(segments).collect())
                    }
                }
            }
        }
    }

    fn stage(&self, written: Written) -> Stage {
        let Written { kind, unit, owner, generics, signatures: pieced, site } = written;
        let signatures =
            pieced.into_iter().map(|pieces| pieces.into_iter().map(|piece| self.resolved(piece)).collect()).collect();
        Stage { kind, unit, owner, generics, signatures, site }
    }

    fn called(call: Call<'_>) -> Option<Vec<String>> {
        match call.func().kind() {
            ExprKind::Path(path) => Some(path.spelled())
                .filter(|spelled| !spelled.last().and_then(|last| last.chars().next()).is_some_and(char::is_uppercase)),
            _ => None,
        }
    }
}

impl Hooks for DisjointedPipelines<'_> {
    fn import(&mut self, item: Use<'_>) -> Descent {
        let leaves = item.leaves().into_iter().filter_map(|leaf| {
            let end = leaf.end();
            let bound = end.bound?.text();
            let original = end.original.map(Name::text).filter(|name| name != DisjointedPipelines::SELF_LEAF);
            let path: Vec<String> = leaf.path().iter().map(|name: &Name<'_>| name.text()).chain(original).collect();
            let named = match bound.as_str() {
                DisjointedPipelines::SELF_LEAF => path.last().cloned().unwrap_or_default(),
                _ => bound,
            };
            Some((named, path))
        });
        let earlier = mem::take(&mut self.uses);
        self.uses = earlier.into_iter().chain(leaves).collect();
        Descent::Into
    }

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let owner = item.ty().bare().last().map(|segment| segment.name().text());
        let traited = item.implemented();
        let generics = item.generics().names();
        let foreign = traited.map(|path| Written {
            kind: Kind::Foreign,
            unit: self.source.module().crate_root().display().to_string(),
            owner: owner.clone(),
            generics: generics.clone(),
            signatures: vec![vec![Piece::Named(Path::spelled(path))]],
            site: self.site(item.line()..=item.close()),
        });
        self.written.gathering(Vec::from_iter(foreign));
        let implementing = traited.map_or(Implementing::Inherent, |_trait| Implementing::Trait);
        self.impls.joining(vec![Open { owner, implementing, generics }]);
        Descent::Into
    }

    fn left_implementation(&mut self, _: Impl<'_>) {
        self.impls.pop();
    }

    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        let interface =
            Interface { name: item.name().text(), generics: item.generics().names(), signatures: Vec::new() };
        self.traits.joining(vec![interface]);
        Descent::Into
    }

    fn left_item_trait(&mut self, item: Trait<'_>) {
        let closed = self.traits.pop();
        let written = closed.filter(|interface| !interface.signatures.is_empty()).map(|interface| Written {
            kind: Kind::Interface,
            unit: self.unit(Some(&interface.name)),
            owner: Some(interface.name),
            generics: interface.generics,
            signatures: interface.signatures,
            site: self.site(item.line()..=item.close()),
        });
        self.written.gathering(Vec::from_iter(written));
    }

    fn function(&mut self, function: Function<'_>) -> Descent {
        let signature = function.signature();
        let lines = function.lines();
        self.bodies.joining(vec![Body { site: self.site(lines.clone()), calls: Vec::new() }]);
        let open = self.impls.last();
        let placed = DisjointedPipelines::placed(function);
        let implementing = open.map(|within| within.implementing);
        match (function.held(), implementing, placed, signature.parameters().next()) {
            (Held::Declared, _, _, _) => {
                let declared = DisjointedPipelines::written(signature);
                let generics = signature.generics().names();
                let opened = self.traits.pop();
                let grown = opened.map(|interface| Interface {
                    generics: interface.generics.into_iter().chain(generics).collect(),
                    signatures: interface.signatures.into_iter().chain([declared]).collect(),
                    ..interface
                });
                self.traits.joining(Vec::from_iter(grown));
                Descent::Into
            }
            (Held::Member, Some(Implementing::Trait), _, _)
            | (Held::Free | Held::Member, _, Placed::Entry, _)
            | (Held::Free | Held::Member, _, Placed::Callable, None) => Descent::Into,
            (Held::Free | Held::Member, _, Placed::Callable, Some(_taken)) => {
                let owner = open.and_then(|within| within.owner.clone());
                let generics = open
                    .map_or_default(|within| within.generics.clone())
                    .into_iter()
                    .chain(signature.generics().names())
                    .collect();
                let written = Written {
                    kind: Kind::Stage,
                    unit: self.unit(owner.as_ref()),
                    owner,
                    generics,
                    signatures: vec![DisjointedPipelines::written(signature)],
                    site: self.site(lines),
                };
                self.written.gathering(vec![written]);
                Descent::Into
            }
        }
    }

    fn left_function(&mut self, _: Function<'_>) {
        let closed = self.bodies.pop();
        let root = self.source.module().crate_root().display().to_string();
        let called = closed.iter().flat_map(|body| {
            body.calls.iter().map(|call| Written {
                kind: Kind::Call,
                unit: root.clone(),
                owner: None,
                generics: Vec::new(),
                signatures: vec![vec![Piece::Named(call.clone())]],
                site: body.site.clone(),
            })
        });
        let calls: Vec<Written> = called.collect();
        let chained = closed.map(|body| Written {
            kind: Kind::Chain,
            unit: format!("{}:{}", body.site.path.0.display(), body.site.start.0),
            owner: None,
            generics: Vec::new(),
            signatures: body.calls.into_iter().map(|call| vec![Piece::Named(call)]).collect(),
            site: body.site,
        });
        self.written.gathering(calls);
        self.written.gathering(Vec::from_iter(chained));
    }

    fn expr(&mut self, expr: Expr<'_>) -> Descent {
        let called = match expr.kind() {
            ExprKind::Call(call) => DisjointedPipelines::called(call),
            ExprKind::MethodCall(call) => match call.receiver().kind() {
                ExprKind::Path(path) if path.spelled() == [DisjointedPipelines::SELF_LEAF] => {
                    Some(vec![String::from(Roles::SELF_TYPE), call.method().text()])
                }
                _ => None,
            },
            _ => None,
        };
        let open = self.bodies.pop();
        let grown = open.map(|body| Body { calls: body.calls.into_iter().chain(called).collect(), ..body });
        self.bodies.joining(Vec::from_iter(grown));
        Descent::Into
    }
}

impl<'file> Lint<'file> for DisjointedPipelines<'file> {
    const HEADLINE: &'static str = "one job is one pipeline: stages of the same shape are instances of one generic, \
                                    driven in one place";

    type Fact = PipelineFacts;

    fn new(source: &'file Source) -> DisjointedPipelines<'file> {
        DisjointedPipelines {
            source,
            uses: BTreeMap::new(),
            impls: Vec::new(),
            traits: Vec::new(),
            bodies: Vec::new(),
            written: Gathered::default(),
        }
    }

    fn fact(self, _: &'file Source) -> PipelineFacts {
        let written = self.written.iter().cloned().collect::<Vec<Written>>();
        PipelineFacts(written.into_iter().map(|each| self.stage(each)).collect())
    }
}

impl PipelineFacts {
    const LEAST: usize = 2;

    pub(crate) fn families(&self, packages: &[Arc<Package>]) -> Families {
        let workspace: BTreeSet<String> = packages.iter().map(|package| package.crate_name()).collect();
        let roles = Roles { workspace: &workspace };
        let grouped = self
            .0
            .iter()
            .filter_map(|stage| roles.keyed(stage).map(|key| ((stage.kind, key), stage)))
            .map(|(key, stage)| BTreeMap::from([(key, vec![stage])]));
        let keyed: BTreeMap<(Kind, String), Vec<&Stage>> = Measure::total(grouped);
        Families(
            keyed
                .into_iter()
                .filter(|((kind, _shape), stages)| {
                    stages.iter().map(|stage| &stage.unit).collect::<BTreeSet<&String>>().len() >= kind.least()
                })
                .map(|((kind, shape), stages)| Family {
                    kind,
                    shape: Shape(shape),
                    sites: stages
                        .into_iter()
                        .map(|stage| stage.site.clone())
                        .collect::<BTreeSet<Site>>()
                        .into_iter()
                        .collect(),
                })
                .collect(),
        )
    }
}

impl Families {
    pub(crate) fn listed(&self) -> &[Family] {
        &self.0
    }
}

impl Roles<'_> {
    const STD: [&'static str; 3] = ["std", "core", "alloc"];
    const PRELUDE: [&'static str; 22] = [
        "Option",
        "Result",
        "Vec",
        "Box",
        "String",
        "Iterator",
        "IntoIterator",
        "Fn",
        "FnMut",
        "FnOnce",
        "Send",
        "Sync",
        "AsRef",
        "AsMut",
        "Default",
        "From",
        "Into",
        "TryFrom",
        "TryInto",
        "ToString",
        "ToOwned",
        "Clone",
    ];
    const TEXT: [&'static str; 2] = ["str", "String"];
    const PATHS: [&'static str; 5] = ["Path", "PathBuf", "OsStr", "OsString", "Location"];
    const NUMBERS: [&'static str; 14] =
        ["u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32", "f64"];
    const CONTAINERS: [&'static str; 22] = [
        "Option",
        "Result",
        "Vec",
        "Box",
        "Arc",
        "Rc",
        "BTreeMap",
        "BTreeSet",
        "HashMap",
        "HashSet",
        "VecDeque",
        "Cow",
        "Cell",
        "RefCell",
        "Mutex",
        "Iterator",
        "IntoIterator",
        "Fn",
        "FnMut",
        "FnOnce",
        "Send",
        "Sync",
    ];
    const EFFECTS: [&'static str; 7] = ["fs", "env", "io", "process", "time", "net", "thread"];
    const ALGEBRA: [&'static str; 8] = ["Add", "AddAssign", "Sub", "Mul", "Sum", "Product", "FromIterator", "Extend"];
    const KEYWORDS: [&'static str; 6] = ["impl", "dyn", "mut", "Item", "Output", "for"];
    const SELF_TYPE: &'static str = "Self";
    const ABSTRACT: [&'static str; 9] = ["T", "Self", "Num", "impl", "dyn", "mut", "Item", "Output", "for"];

    fn origin<'path>(&self, segments: &'path [String]) -> Origin<'path> {
        let root = segments.first().map_or("", String::as_str);
        let module = segments.get(1).map_or("", String::as_str);
        let last = segments.last().map_or("", String::as_str);
        match root {
            _ if Roles::STD.contains(&root) => Origin::Standard { module, last },
            _ if root == Roles::SELF_TYPE
                || DisjointedPipelines::LOCAL_ROOTS.contains(&root)
                || self.workspace.contains(root) =>
            {
                Origin::Workspace
            }
            _ => Origin::Foreign,
        }
    }

    fn role(&self, named: &Named, stage: &Stage) -> String {
        match named {
            Named::Mark(mark) => mark.clone(),
            Named::Local(name) => Roles::local(name, stage),
            Named::Resolved(segments) => match self.origin(segments) {
                Origin::Standard { last, .. } => Roles::standard(last),
                Origin::Workspace => Roles::local(segments.last().map_or("", String::as_str), stage),
                Origin::Foreign => segments.last().cloned().unwrap_or_default(),
            },
        }
    }

    fn reached(&self, segments: &[String], reach: Reach) -> Option<String> {
        let effect = |module: &str| Roles::EFFECTS.contains(&module);
        let reached = match (self.origin(segments), reach) {
            (Origin::Standard { module, .. }, Reach::Callee) if effect(module) => Some(segments),
            (Origin::Foreign | Origin::Workspace, Reach::Callee) => Some(segments),
            (Origin::Standard { module, .. }, Reach::Port) if effect(module) => segments.get(..2),
            (Origin::Foreign, Reach::Port) => segments.get(..1),
            (Origin::Standard { .. }, Reach::Callee | Reach::Port) | (Origin::Workspace, Reach::Port) => None,
        };
        reached.map(|prefix| prefix.join(DisjointedPipelines::PATH_JOINT))
    }

    fn local(name: &str, stage: &Stage) -> String {
        match name {
            _ if Roles::KEYWORDS.contains(&name) => name.to_owned(),
            _ if name == Roles::SELF_TYPE || stage.owner.as_deref() == Some(name) => String::from("Self"),
            _ if stage.generics.iter().any(|generic| generic == name) => String::from("T"),
            _ => Roles::standard(name),
        }
    }

    fn standard(name: &str) -> String {
        match name {
            _ if Roles::TEXT.contains(&name) => String::from("Text"),
            _ if Roles::PATHS.contains(&name) => String::from("Path"),
            _ if Roles::NUMBERS.contains(&name) => String::from("Num"),
            _ => name.to_owned(),
        }
    }

    fn shape(&self, stage: &Stage, signature: &[Named]) -> String {
        signature.iter().map(|named| self.role(named, stage)).collect::<Vec<String>>().concat()
    }

    fn keyed(&self, stage: &Stage) -> Option<String> {
        match stage.kind {
            Kind::Stage => {
                let signature = stage.signatures.first()?;
                let informative = signature
                    .iter()
                    .filter(|named| !matches!(named, Named::Mark(_)))
                    .map(|named| self.role(named, stage))
                    .any(|role| {
                        !Roles::ABSTRACT.contains(&role.as_str()) && !Roles::CONTAINERS.contains(&role.as_str())
                    });
                informative.then(|| self.shape(stage, signature))
            }
            Kind::Interface => {
                let shapes: BTreeSet<String> =
                    stage.signatures.iter().map(|signature| self.shape(stage, signature)).collect();
                Some(shapes.into_iter().collect::<Vec<String>>().join(" ; "))
            }
            Kind::Foreign => match stage.signatures.first()?.first()? {
                Named::Resolved(segments) => {
                    let shared = match self.origin(segments) {
                        Origin::Standard { last, .. } => Roles::ALGEBRA.contains(&last),
                        Origin::Foreign => true,
                        Origin::Workspace => false,
                    };
                    shared.then(|| segments.join(DisjointedPipelines::PATH_JOINT))
                }
                Named::Local(name) if Roles::ALGEBRA.contains(&name.as_str()) => Some(name.clone()),
                Named::Mark(_) | Named::Local(_) => None,
            },
            Kind::Call => match stage.signatures.first()?.first()? {
                Named::Resolved(segments) => self.reached(segments, Reach::Port),
                Named::Mark(_) | Named::Local(_) => None,
            },
            Kind::Chain => {
                let effects: BTreeSet<String> = stage
                    .signatures
                    .iter()
                    .filter_map(|signature| match signature.first()? {
                        Named::Resolved(segments) => self.reached(segments, Reach::Callee),
                        Named::Mark(_) | Named::Local(_) => None,
                    })
                    .collect();
                (effects.len() >= PipelineFacts::LEAST)
                    .then(|| effects.into_iter().collect::<Vec<String>>().join(" + "))
            }
        }
    }
}

impl Kind {
    const REPEATED: usize = 3;

    fn least(self) -> usize {
        match self {
            Kind::Chain => Kind::REPEATED,
            Kind::Stage | Kind::Interface | Kind::Foreign | Kind::Call => PipelineFacts::LEAST,
        }
    }
}

impl Family {
    pub(crate) const LEAST: usize = PipelineFacts::LEAST;

    pub(crate) fn sites(&self) -> &[Site] {
        &self.sites
    }

    pub(crate) fn within(&self, files: &BTreeSet<&str>) -> usize {
        self.sites.iter().filter(|site| files.iter().any(|file| site.holding(file).is_some())).count()
    }

    pub(crate) fn key(&self) -> String {
        format!("{} {}", self.kind, self.shape.0)
    }
}

impl Site {
    pub(crate) fn holding(&self, file: &str) -> Option<RangeInclusive<usize>> {
        (self.path.0 == Location::from(file)).then_some(self.start.0..=self.end.0)
    }
}
