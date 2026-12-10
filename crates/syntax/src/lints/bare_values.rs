use pipeline::Gathered;

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks, Node, Nodes};
use crate::lint::{Lint, Telling};
use crate::lints::BareOutcomes;
use crate::model::{Expr, ExprKind, LiteralKind, Name, Path};
use crate::source::{Place, Source};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bare {
    Forged,
    Witness,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Written {
    Unit,
    Zero,
}

#[derive(Debug)]
struct Making<'expr> {
    name: Name<'expr>,
    arguments: Vec<Expr<'expr>>,
}

#[derive(Debug)]
pub(crate) struct BareValues<'file> {
    source: &'file Source,
    found: Gathered<Found>,
}

impl Written {
    const ZERO: &'static str = "0";

    fn read(self, written: Option<Expr<'_>>) -> Option<Expr<'_>> {
        let digits = |read: LiteralKind| matches!(read, LiteralKind::Integer(shown) if shown == Written::ZERO);
        written.filter(|only| match self {
            Written::Unit => matches!(only.kind(), ExprKind::Tuple(tuple) if tuple.iter().len() == 0),
            Written::Zero => matches!(only.kind(), ExprKind::Lit(literal) if digits(literal.kind())),
        })
    }

    fn only<'expr>(self, arguments: &[Expr<'expr>]) -> Option<Expr<'expr>> {
        let sole = match arguments {
            [only] => Some(*only),
            _ => None,
        };
        self.read(sole)
    }
}

impl Bare {
    const EXIT: &'static str = "ExitCode";
    const FROM: &'static str = "from";
    const SOME: &'static str = "Some";
    const SUCCESS: &'static str = "SUCCESS";
    const THEN_SOME: &'static str = "then_some";

    fn exit<'path>(path: Path<'path>, last: &str) -> Option<Name<'path>> {
        let segments: Vec<Name<'_>> = path.names().collect();
        match segments.as_slice() {
            [.., owner, tail] if *owner == Bare::EXIT && *tail == last => Some(*tail),
            _ => None,
        }
    }

    fn found(self, name: Name<'_>) -> Found {
        match self {
            Bare::Forged => {
                let said = format_args!("ExitCode::{} written in a test", name.text());
                Found::at(name.line(), said, BareValues::FORGED)
            }
            Bare::Witness => {
                let said = format_args!("{}(()) builds an Option<()>", name.text());
                Found::at(name.line(), said, BareOutcomes::WITNESS)
            }
        }
    }
}

impl<'expr> Making<'expr> {
    fn of(written: Expr<'expr>) -> Option<Making<'expr>> {
        match written.kind() {
            ExprKind::Call(call) => match call.func().kind() {
                ExprKind::Path(called) => {
                    let arguments: Vec<Expr<'expr>> = call.args().collect();
                    let made = called.single().filter(|name| *name == Bare::SOME);
                    let zero = Written::Zero.only(&arguments);
                    let built = zero.and_then(|_digits| Bare::exit(called, Bare::FROM));
                    made.or(built).map(|name| Making { name, arguments })
                }
                _ => None,
            },
            ExprKind::MethodCall(call) => {
                let made = Some(call.method()).filter(|name| *name == Bare::THEN_SOME);
                made.map(|name| Making { name, arguments: call.args().collect() })
            }
            ExprKind::Path(constant) => {
                let named = Bare::exit(constant, Bare::SUCCESS);
                named.map(|name| Making { name, arguments: Vec::new() })
            }
            _ => None,
        }
    }

    fn bare(&self) -> Option<Bare> {
        let witnessed = Written::Unit.only(&self.arguments).map(|_unit| Bare::Witness);
        let exit = self.name == Bare::SUCCESS || self.name == Bare::FROM;
        witnessed.or(exit.then_some(Bare::Forged))
    }
}

impl BareValues<'_> {
    const FORGED: &'static str = "a test's exit code comes only from a check: Passed::equal, when, succeeded or all";

    fn told(&self, making: &Making<'_>) -> Option<Found> {
        let bare = making.bare()?;
        let shown = match bare {
            Bare::Forged => (self.source.place() == Place::Tests).then_some(bare),
            Bare::Witness => Some(bare),
        };
        shown.map(|told| told.found(making.name))
    }
}

impl Hooks for BareValues<'_> {
    const READS: Nodes = Nodes::of(&[Node::Expr]);

    fn expr(&mut self, written: Expr<'_>) -> Descent {
        let read = Making::of(written).and_then(|making| self.told(&making));
        self.found.gathering(Vec::from_iter(read));
        Descent::Into
    }
}

impl<'file> Lint<'file> for BareValues<'file> {
    const HEADLINE: &'static str = BareOutcomes::HEADLINE;

    fn new(source: &'file Source) -> BareValues<'file> {
        BareValues { source, found: Gathered::default() }
    }
}

impl<'file> Telling<'file> for BareValues<'file> {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        Findings::found(BareValues::HEADLINE, source.shown(), self.found)
    }
}
