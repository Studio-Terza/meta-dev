use std::sync::Arc;
use std::{mem, slice};

use claims::{
    Anchor, Claim, Declared, Extent, Filing, Grain, Heard, Item, Kind, Known, Line, Looping, Mark, ModulePath, Named,
    Reach, Relation, Said, Step, Utterance, Writing,
};
use file_ports::{Joint, Text};
use invariants::Ignoring;
use number_ports::{Count, Ordinal};
use pipeline::{Gathered, Measure};
use rustc_lexer::{FrontmatterAllowed, TokenKind, strip_shebang, tokenize};
use syn::visit::{self, Visit};
use syn::{
    Attribute as RawAttribute, BinOp, Block, Expr, ExprAssign, ExprBinary, ExprForLoop, ExprIf, ExprLit, ExprLoop,
    ExprWhile, ImplItem, ImplItemConst, ImplItemFn, Item as RawItem, ItemConst, ItemEnum, ItemFn, ItemImpl, ItemMacro,
    ItemMod, ItemStatic, ItemStruct, ItemTrait, ItemTraitAlias, ItemType, ItemUnion, ItemUse, LifetimeParam, Macro,
    Path, Stmt, TraitItem, TraitItemConst, TraitItemFn, TypePath, TypeTraitObject, VisRestricted,
};

use crate::expansion::{Expansion, Quoted};
use crate::ignored::Ignored;
use crate::lined::Lined;
use crate::model::{
    Assigned, Attribute, Attributes, Bound, Constructor, Field, Generics, Header, Import, Imports, Leaf, Leaves,
    Signature, Stated, Word,
};
use crate::parsed::Parsed;
use crate::spelling::{Reached, Rooting, Spelling};
use crate::titled::Titled;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Signature,
    Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reading {
    Written,
    Quoted,
}

#[derive(Clone, Debug)]
struct Naming {
    item: Item,
    anchor: Anchor,
    address: Vec<Step>,
}

#[derive(Clone, Debug)]
struct Scoped {
    owner: Item,
    parameters: Vec<Named>,
}

#[derive(Clone, Debug)]
struct Within {
    colour: Vec<Naming>,
    node: Item,
    scoped: Scoped,
}

#[derive(Debug)]
struct Declaring {
    scoped: Scoped,
    stated: Vec<Claim>,
}

#[derive(Debug)]
struct Comments(Vec<Line>);

#[derive(Clone, Debug)]
struct Opened {
    at: Ordinal,
    path: ModulePath,
}

#[derive(Debug)]
pub(crate) struct Sourced<'read> {
    pub filing: Filing,
    pub text: &'read Text,
    pub parsed: &'read Parsed,
}

#[derive(Debug)]
struct Listener {
    modules: Vec<Opened>,
    latest: Ordinal,
    within: Option<Within>,
    speakers: Vec<Item>,
    part: Part,
    reading: Reading,
    heard: Heard,
}

impl From<&Text> for Comments {
    fn from(text: &Text) -> Comments {
        let whole = text.as_ref();
        let shebang = strip_shebang(whole).unwrap_or(0);
        let tokens = tokenize(whole.get(shebang..).unwrap_or_default(), FrontmatterAllowed::Yes);
        let lexed = tokens.scan((shebang, 0), |(offset, above), token| {
            let earlier = *above;
            let end = *offset + usize::try_from(token.len).ignoring(Ignored::BeyondRange)?;
            let crossed = whole.get(*offset..end).map_or(0, |spelled| spelled.matches('\n').count());
            (*offset, *above) = (end, earlier + crossed);
            let comment = matches!(token.kind, TokenKind::LineComment { .. } | TokenKind::BlockComment { .. });
            Some(comment.then(|| Line::new(Ordinal::past(Count::new(earlier)))))
        });
        Comments(lexed.flatten().collect())
    }
}

impl From<Scoped> for Within {
    fn from(scoped: Scoped) -> Within {
        Within { colour: Vec::new(), node: scoped.owner.clone(), scoped }
    }
}

impl Leaves {
    fn slotted(above: &Item, held: &Item, leaves: &[Naming], line: Line) -> Vec<Claim> {
        let spotted = leaves.iter().flat_map(|leaf| {
            let spot = held.stepping(leaf.address.iter().cloned());
            let grown = Claim::new(held.clone(), Relation::Declares, spot.clone(), line);
            [grown, Claim::new(spot, Relation::Names(leaf.anchor), leaf.item.clone(), line)]
        });
        let grown = Claim::new(above.clone(), Relation::Declares, held.clone(), line);
        [grown].into_iter().chain(spotted).collect()
    }
}

impl From<Sourced<'_>> for Heard {
    fn from(sourced: Sourced<'_>) -> Heard {
        let Sourced { filing, text, parsed } = sourced;
        let module = filing.module.clone();
        let own = Claim::new(module.root.clone(), Relation::Declares, module.own.clone(), Line::default());
        let commented = Comments::from(text).0.into_iter().map(|line| Utterance { said: Said::Commented, line });
        let heard = Heard {
            filing: Arc::new(filing),
            declared: Vec::new(),
            opened: vec![module.own.clone()],
            claims: Gathered::from_iter([own]),
            spoken: Gathered::default(),
            said: commented.collect(),
            extents: Gathered::default(),
        };
        let latest = Ordinal::default();
        let mut listener = Listener {
            modules: vec![Opened { at: latest, path: module }],
            latest,
            within: None,
            speakers: Vec::new(),
            part: Part::Signature,
            reading: Reading::Written,
            heard,
        };
        parsed.walk(&mut listener);
        listener.heard
    }
}

impl Listener {
    fn placed(&mut self, titled: Titled, whole: &impl Lined) {
        let lines = whole.lines();
        let extents = titled.0.into_iter().map(|named| Extent { named, lines: lines.clone() });
        self.heard.extents.gathering(extents.collect());
    }

    fn path(&self) -> &ModulePath {
        self.modules.last().map_or(&self.heard.filing.module, |open| &open.path)
    }

    fn module(&self) -> &Item {
        &self.path().own
    }

    fn anchor(&self, writing: Writing) -> Anchor {
        Anchor::Written { writing, opened: self.modules.last().map_or_default(|open| open.at) }
    }

    fn told(&mut self, claims: Vec<Claim>) {
        match self.part {
            Part::Signature => self.heard.claims.gathering(claims),
            Part::Body => self.heard.spoken.gathering(claims),
        }
    }

    fn uttered(&mut self, said: Said, line: Line) {
        self.heard.said.gathering(vec![Utterance { said, line }]);
    }

    fn inside(&mut self, walk: impl FnOnce(&mut Listener)) {
        let outer = mem::replace(&mut self.part, Part::Body);
        walk(self);
        self.part = outer;
    }

    fn open(&mut self, within: Option<Within>, walk: impl FnOnce(&mut Listener)) {
        let outer = mem::replace(&mut self.within, within);
        walk(self);
        self.within = outer;
    }

    fn speaking(&self, part: Part) -> &Item {
        let speaker = match part {
            Part::Signature => None,
            Part::Body => self.speakers.last(),
        };
        speaker.unwrap_or_else(|| self.module())
    }

    fn spoken(&mut self, kind: Kind, word: &Word, walk: impl FnOnce(&mut Listener)) {
        let above = self.within.as_ref().map_or_else(|| self.module(), |within| &within.node);
        let speaker = above.stepping([Step::of(kind, &word.named)]);
        self.speakers.joining(vec![speaker]);
        walk(self);
        self.speakers.pop();
    }

    fn reached(&self, spelling: &Spelling) -> Option<Reached> {
        spelling.reached(&self.module().inside())
    }

    fn naming(
        &self,
        spelling: &Spelling,
        kind: Kind,
        subject: &Item,
        relation: fn(Anchor) -> Relation,
    ) -> Option<Claim> {
        let reached = self.reached(spelling)?;
        let object = self.heard.filing.krate.below(kind, &reached.names);
        Some(Claim::new(subject.clone(), relation(self.anchor(reached.writing)), object, spelling.line))
    }

    fn owning(&self, leaves: &Leaves) -> Option<Item> {
        let (head, arguments) = leaves.written.split_first()?;
        let node = match &head.made {
            Constructor::Named(spelling) => {
                let written = self.reached(spelling)?;
                let within = match written.writing {
                    Writing::Rooted => &self.heard.filing.module.root,
                    Writing::Below | Writing::Global => self.module(),
                };
                within.below(Kind::Type, &written.names)
            }
            Constructor::Builtin(built) => built.item(Kind::Type),
        };
        Some(self.arguing(&node, arguments))
    }

    fn arguing(&self, node: &Item, arguments: &[Leaf]) -> Item {
        let argued = arguments.iter().map(|leaf| {
            let item = match &leaf.made {
                Constructor::Named(spelling) => self.module().below(leaf.spoken, &spelling.names),
                Constructor::Builtin(built) => built.item(leaf.spoken),
            };
            let spelled = Joint::Path.joining(item.spelled(Grain::Whole));
            Step::of(leaf.spoken, &Named::told(&spelled))
        });
        node.stepping(argued)
    }

    fn written(&self, scoped: &Scoped, leaves: &Leaves) -> Vec<Naming> {
        leaves.written.iter().filter_map(|leaf| self.leaf(scoped, leaf)).collect()
    }

    fn leaf(&self, scoped: &Scoped, leaf: &Leaf) -> Option<Naming> {
        let address = leaf.address.clone();
        let spelling = match &leaf.made {
            Constructor::Named(spelling) => spelling,
            Constructor::Builtin(built) => {
                return Some(Naming { item: built.item(Kind::Type), anchor: Anchor::Known, address });
            }
        };
        let (first, rest) = spelling.names.split_first()?;
        let own = first.known().filter(|known| *known == Known::Itself).map(|_own| scoped.owner.clone());
        let grown = Ordinal::every().zip(&scoped.parameters).find(|(_at, parameter)| *parameter == first);
        let bound = own.or_else(|| grown.map(|(at, _parameter)| Item::parameter(at)));
        let within = bound.map(|held| {
            let deeper = rest.iter().map(|named| Step::of(leaf.spoken, named));
            Naming { item: held.stepping(deeper), anchor: Anchor::Known, address: address.clone() }
        });
        within.or_else(|| {
            let written = self.reached(spelling)?;
            let item = self.heard.filing.krate.below(leaf.spoken, &written.names);
            Some(Naming { item, anchor: self.anchor(written.writing), address })
        })
    }

    fn declaring(&self, kind: Kind, header: &Header, reach: Reach) -> Declaring {
        let Header { word, generics } = header;
        let module = self.module();
        let owner = module.below(kind, slice::from_ref(&word.named));
        let declared = Claim::new(module.clone(), Relation::Declares, owner.clone(), word.line);
        let exported = reach.exporting(module, &owner, word.line);
        let scoped = Scoped { owner, parameters: generics.names.clone() };
        let bounds = self.bounding(&scoped.owner, &scoped, &generics.bounds, word.line);
        Declaring { stated: [declared].into_iter().chain(exported).chain(bounds).collect(), scoped }
    }

    fn bounding(&self, node: &Item, scoped: &Scoped, bounds: &Leaves, line: Line) -> Vec<Claim> {
        Leaves::slotted(node, &node.marking(Mark::Bounded), &self.written(scoped, bounds), line)
    }

    fn holding(&self, header: &Header, reach: Reach, fields: Vec<Field>, worn: &Attributes) -> Vec<Claim> {
        let Declaring { scoped, stated } = self.declaring(Kind::Type, header, reach);
        let owner = &scoped.owner;
        let held = Ordinal::every().zip(fields).flat_map(|(at, field)| {
            let spot = owner.stepping([Step::Spot(at), Step::Marked(Mark::Held)]);
            let shown = field.reach.exporting(owner, &spot, field.line);
            Leaves::slotted(owner, &spot, &self.written(&scoped, &field.leaves), field.line).into_iter().chain(shown)
        });
        let implements = worn
            .listed(Known::Derive)
            .filter_map(|spelling| self.naming(spelling, Kind::Macro, owner, Relation::Implements));
        stated.into_iter().chain(held.collect::<Vec<Claim>>()).chain(implements).collect()
    }

    fn stating(&self, within: &Within, signature: &Signature, reach: Reach) -> Vec<Claim> {
        let Signature { header: Header { word, generics }, receiver, taken, given } = signature;
        let owner = &within.scoped.owner;
        let parameters = within.scoped.parameters.iter().chain(&generics.names).cloned().collect();
        let scoped = &Scoped { owner: owner.clone(), parameters };
        let method = within.node.stepping([Step::of(Kind::Term, &word.named)]);
        let declared = Claim::new(owner.clone(), Relation::Declares, method.clone(), word.line);
        let borne = self.heard.filing.krate.marking(*receiver);
        let holds = Claim::new(method.clone(), Relation::Holds, borne, word.line);
        let slotted = |held: &Item, leaves: &[Naming], line: Line| Leaves::slotted(&method, held, leaves, line);
        let colour =
            within.colour.first().map(|_held| slotted(&method.marking(Mark::Coloured), &within.colour, word.line));
        let returned = given
            .as_ref()
            .map(|leaves| slotted(&method.marking(Mark::Returned), &self.written(scoped, leaves), word.line));
        let bounded =
            generics.bounds.written.first().map(|_bound| {
                slotted(&method.marking(Mark::Bounded), &self.written(scoped, &generics.bounds), word.line)
            });
        let received = Ordinal::every().zip(taken).flat_map(|(at, parameter)| {
            let bound = parameter.binding.as_ref().map(|named| Step::of(Kind::Local, named));
            let spot = method.stepping([Step::Spot(at)].into_iter().chain(bound));
            slotted(&spot, &self.written(scoped, &parameter.leaves), parameter.line)
        });
        let apart = [colour, returned, bounded].into_iter().flatten().flatten();
        let shown = reach.exporting(owner, &method, word.line);
        [declared, holds].into_iter().chain(shown).chain(apart).chain(received).collect()
    }

    fn free(&self, signature: &Signature, reach: Reach, worn: &Attributes) -> Vec<Claim> {
        let module = self.module().clone();
        let Word { named: spoken, line } = &signature.header.word;
        let method = module.stepping([Step::of(Kind::Term, spoken)]);
        let scoped = Scoped { owner: module.clone(), parameters: Vec::new() };
        let holds = worn
            .marks()
            .map(|mark| Claim::new(method.clone(), Relation::Holds, self.heard.filing.krate.marking(mark), *line));
        let derived = worn.listed(Known::ProcMacroDerive).next();
        let shown = derived.map_or(reach, |_derived| Reach::Internal);
        let named = derived.and_then(|spelling| {
            let derive = module.stepping([Step::of(Kind::Macro, spelling.last()?)]);
            Some(Claim::new(module.clone(), Relation::Exports, derive, spelling.line))
        });
        let within = Within::from(scoped);
        self.stating(&within, signature, shown).into_iter().chain(holds).chain(named).collect()
    }

    fn method(&self, signature: &Signature, reach: Reach) -> Vec<Claim> {
        self.within.as_ref().map_or_default(|open| {
            let worn = open.colour.first().map_or(reach, |_worn| Reach::Exported);
            self.stating(open, signature, worn)
        })
    }

    fn importing(&self, imports: impl IntoIterator<Item = Import>, reach: Reach) -> Vec<Claim> {
        let module = self.module();
        let named = imports.into_iter().flat_map(|import| {
            let alias = match &import.bound {
                Bound::Named(name) => module.below(Kind::Term, slice::from_ref(name)),
                Bound::Whole => module.marking(Mark::UsedWhole),
            };
            let exported = match (reach, &import.bound) {
                (Reach::Exported, Bound::Named(_)) => Some(module.marking(Mark::Exported)),
                (Reach::Exported, Bound::Whole) => Some(alias.marking(Mark::Exported)),
                (Reach::Internal, _) => None,
            };
            let naming = [module.clone()].into_iter().chain(exported);
            let spelling = &import.spelling;
            let names = naming.filter_map(|subject| self.naming(spelling, Kind::Term, &subject, Relation::Names));
            let bound = self.naming(spelling, Kind::Term, &alias, Relation::Binds);
            names.chain(bound).collect::<Vec<Claim>>()
        });
        named.collect()
    }

    fn attributed(&mut self, attribute: Attribute) {
        let Attribute { known, line, metas, quoted } = attribute;
        let krate = &self.heard.filing.krate;
        let assigned = |key: Known| {
            let mut named = metas.iter().filter(move |meta| meta.path.last().and_then(Named::known) == Some(key));
            named.find_map(|meta| meta.text.clone())
        };
        let foreign: Vec<(Kind, Named)> = match known {
            Some(Known::Request) => assigned(Known::Program).map(|name| (Kind::Program, name)).into_iter().collect(),
            Some(Known::Protocol) => assigned(Known::Name).map(|name| (Kind::Protocol, name)).into_iter().collect(),
            Some(Known::Statement) => quoted.into_iter().map(|name| (Kind::Query, name)).collect(),
            Some(Known::Embedded | Known::Configured | Known::Schema) => {
                quoted.into_iter().map(|name| (Kind::Data, name)).collect()
            }
            _ => Vec::new(),
        };
        let stated = foreign.into_iter().map(|(kind, name)| {
            let named = krate.stepping([Step::of(kind, &name)]);
            Claim::new(self.module().clone(), Relation::Names(Anchor::Known), named, line)
        });
        self.told(stated.collect());
        let documented = metas.iter().filter_map(|meta| meta.path.last().and_then(Named::known));
        let marked = match known {
            Some(Known::Doc) => documented.collect(),
            other => Vec::from_iter(other),
        };
        let heard = marked.into_iter().map(|mark| Utterance { said: Said::Attributed(mark), line });
        self.heard.said.gathering(heard.collect());
    }

    fn local(&mut self, target: Assigned, said: Said, line: Line) {
        match target {
            Assigned::Local => self.uttered(said, line),
            Assigned::Held => {}
        }
    }

    fn quoted(&mut self, quoted: Quoted) {
        let Quoted { absolutes, attributes } = quoted;
        let quoting = self.module().marking(Mark::Quoted);
        let spelled = absolutes.iter();
        let named =
            spelled.filter_map(|spelling| self.naming(spelling, Kind::Term, &quoting, Relation::Names)).collect();
        self.heard.spoken.gathering(named);
        let _read: Count = Count::of(attributes.into_iter().map(|attribute| self.attributed(attribute)));
    }
}

impl<'ast> Visit<'ast> for Listener {
    fn visit_item(&mut self, item: &'ast RawItem) {
        self.placed(Titled::from(item), item);
        visit::visit_item(self, item);
        match self.part {
            Part::Signature => {}
            Part::Body => self.uttered(Said::Nested, item.line()),
        }
    }

    fn visit_impl_item(&mut self, member: &'ast ImplItem) {
        self.placed(Titled::from(member), member);
        visit::visit_impl_item(self, member);
    }

    fn visit_trait_item(&mut self, member: &'ast TraitItem) {
        self.placed(Titled::from(member), member);
        visit::visit_trait_item(self, member);
    }

    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        let word = Word::from(&module.ident);
        let above = self.path().clone();
        let child = above.child(&word.named, module.vis.stated());
        let shown = module.vis.stated().exporting(&above.own, &child.own, word.line);
        let (inline, filed) = match (&module.content, self.reading) {
            (Some(_), _) => (Some(Claim::new(above.own, Relation::Declares, child.own.clone(), word.line)), None),
            (None, Reading::Quoted) => (None, None),
            (None, Reading::Written) => {
                let opened = self.modules.iter().skip(1).map(|open| Named::from(&open.path.own)).collect();
                (None, Some(Declared { path: child.clone(), inline: opened, name: word.named }))
            }
        };
        self.told(inline.into_iter().chain(shown).collect());
        self.heard.declared.joining(Vec::from_iter(filed));
        self.latest = self.latest.next();
        self.heard.opened.joining(vec![child.own.clone()]);
        self.modules.joining(vec![Opened { at: self.latest, path: child }]);
        visit::visit_item_mod(self, module);
        self.modules.pop();
    }

    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        let claims = self.importing(Imports::from(item), item.vis.stated());
        self.told(claims);
        visit::visit_item_use(self, item);
    }

    fn visit_item_macro(&mut self, item: &'ast ItemMacro) {
        let worn = Attributes::from(item.attrs.as_slice());
        let shown = worn.worn(Known::MacroExport).next();
        let above = shown.map_or(self.module(), |_exported| &self.heard.filing.module.root);
        let named = item.ident.as_ref().map(Word::from).map_or_default(|word| {
            let made = above.below(Kind::Macro, slice::from_ref(&word.named));
            let reach = shown.map_or(Reach::Internal, |_exported| Reach::Exported);
            let exported = reach.exporting(above, &made, word.line);
            let declared = Claim::new(above.clone(), Relation::Declares, made, word.line);
            [declared].into_iter().chain(exported).collect()
        });
        self.told(named);
        visit::visit_item_macro(self, item);
    }

    fn visit_item_struct(&mut self, item: &'ast ItemStruct) {
        let header = Header { word: Word::from(&item.ident), generics: Generics::from(&item.generics) };
        let fields = item.fields.iter().map(Field::from).collect();
        let worn = Attributes::from(item.attrs.as_slice());
        let claims = self.holding(&header, item.vis.stated(), fields, &worn);
        self.told(claims);
        self.spoken(Kind::Type, &header.word, |speaker| visit::visit_item_struct(speaker, item));
    }

    fn visit_item_enum(&mut self, item: &'ast ItemEnum) {
        let header = Header { word: Word::from(&item.ident), generics: Generics::from(&item.generics) };
        let written = item.variants.iter().flat_map(|variant| variant.fields.iter().map(Field::from));
        let fields = written.map(|field| Field { reach: Reach::Exported, ..field }).collect();
        let worn = Attributes::from(item.attrs.as_slice());
        let claims = self.holding(&header, item.vis.stated(), fields, &worn);
        self.told(claims);
        self.spoken(Kind::Type, &header.word, |speaker| visit::visit_item_enum(speaker, item));
    }

    fn visit_item_union(&mut self, item: &'ast ItemUnion) {
        let header = Header { word: Word::from(&item.ident), generics: Generics::from(&item.generics) };
        let fields = item.fields.named.iter().map(Field::from).collect();
        let worn = Attributes::from(item.attrs.as_slice());
        let claims = self.holding(&header, item.vis.stated(), fields, &worn);
        self.told(claims);
        self.spoken(Kind::Type, &header.word, |speaker| visit::visit_item_union(speaker, item));
    }

    fn visit_item_trait_alias(&mut self, item: &'ast ItemTraitAlias) {
        let header = Header { word: Word::from(&item.ident), generics: Generics::from(&item.generics) };
        let Declaring { scoped, stated } = self.declaring(Kind::Trait, &header, item.vis.stated());
        let renaming = self.heard.filing.krate.marking(Mark::Renaming);
        let renamed = Claim::new(scoped.owner, Relation::Holds, renaming, header.word.line);
        self.told(stated.into_iter().chain([renamed]).collect());
        visit::visit_item_trait_alias(self, item);
    }

    fn visit_item_type(&mut self, item: &'ast ItemType) {
        let header = Header { word: Word::from(&item.ident), generics: Generics::from(&item.generics) };
        let Declaring { scoped, stated } = self.declaring(Kind::Type, &header, item.vis.stated());
        let leaves = Leaves::from(&*item.ty);
        let owner = &scoped.owner;
        let held = Leaves::slotted(owner, &owner.marking(Mark::Held), &self.written(&scoped, &leaves), leaves.line);
        let renaming = self.heard.filing.krate.marking(Mark::Renaming);
        let renamed = Claim::new(owner.clone(), Relation::Holds, renaming, header.word.line);
        self.told(stated.into_iter().chain(held).chain([renamed]).collect());
        visit::visit_item_type(self, item);
    }

    fn visit_item_trait(&mut self, item: &'ast ItemTrait) {
        let header = Header { word: Word::from(&item.ident), generics: Generics::from(&item.generics) };
        let Declaring { scoped, stated } = self.declaring(Kind::Trait, &header, item.vis.stated());
        let acting = item.items.iter().any(|member| matches!(member, TraitItem::Fn(_) | TraitItem::Const(_)));
        let marker = (!acting).then(|| {
            let mark = self.heard.filing.krate.marking(Mark::Marker);
            Claim::new(scoped.owner.clone(), Relation::Holds, mark, header.word.line)
        });
        self.told(stated.into_iter().chain(marker).collect());
        self.open(Some(Within::from(scoped)), |within| visit::visit_item_trait(within, item));
    }

    fn visit_item_impl(&mut self, item: &'ast ItemImpl) {
        let generics = Generics::from(&item.generics);
        let line = item.impl_token.line();
        let worn = item.trait_.as_ref().map(|(_, path, _)| path);
        let within = self.owning(&Leaves::from(&*item.self_ty)).map(|owner| {
            let scoped = Scoped { owner, parameters: generics.names.clone() };
            let leaves = worn.map(Leaves::from);
            let node = self.arguing(&scoped.owner, leaves.as_ref().map_or_default(|held| held.written.as_slice()));
            let colour = leaves.map_or_default(|held| self.written(&scoped, &held));
            Within { colour, node, scoped }
        });
        let stated = within.as_ref().map_or_default(|open| {
            let node = &open.node;
            let owner = &open.scoped.owner;
            let answers = item.items.iter().filter_map(|member| match member {
                ImplItem::Type(answered) => Some(Leaves::from(&answered.ty)),
                _ => None,
            });
            let associated = Ordinal::every().zip(answers).flat_map(|(at, leaves)| {
                let held = node.stepping([Step::Spot(at), Step::Marked(Mark::Bounded)]);
                Leaves::slotted(node, &held, &self.written(&open.scoped, &leaves), leaves.line)
            });
            let coloured = Leaves::slotted(node, &node.marking(Mark::Coloured), &open.colour, line);
            let opening = Attributes::from(item.attrs.as_slice()).opening(line);
            let implements = worn.and_then(|path| {
                let spelling = Spelling { line: opening, ..Spelling::from(path) };
                self.naming(&spelling, Kind::Trait, owner, Relation::Implements)
            });
            let bounds = self.bounding(node, &open.scoped, &generics.bounds, line);
            bounds.into_iter().chain(coloured).chain(associated).chain(implements).collect::<Vec<Claim>>()
        });
        self.told(stated);
        self.open(within, |listener| visit::visit_item_impl(listener, item));
    }

    fn visit_item_fn(&mut self, function: &'ast ItemFn) {
        let worn = Attributes::from(function.attrs.as_slice());
        let claims = self.free(&Signature::from(&function.sig), function.vis.stated(), &worn);
        self.told(claims);
        self.open(None, |module| {
            let called = Word::from(&function.sig.ident);
            module.spoken(Kind::Term, &called, |speaker| visit::visit_item_fn(speaker, function));
        });
    }

    fn visit_impl_item_fn(&mut self, function: &'ast ImplItemFn) {
        let claims = self.method(&Signature::from(&function.sig), function.vis.stated());
        self.told(claims);
        let word = Word::from(&function.sig.ident);
        self.spoken(Kind::Term, &word, |method| visit::visit_impl_item_fn(method, function));
    }

    fn visit_trait_item_fn(&mut self, function: &'ast TraitItemFn) {
        let claims = self.method(&Signature::from(&function.sig), Reach::Exported);
        self.told(claims);
        let word = Word::from(&function.sig.ident);
        self.spoken(Kind::Term, &word, |method| visit::visit_trait_item_fn(method, function));
    }

    fn visit_item_const(&mut self, item: &'ast ItemConst) {
        self.uttered(Said::Constant, item.ident.line());
        visit::visit_item_const(self, item);
    }

    fn visit_item_static(&mut self, item: &'ast ItemStatic) {
        self.uttered(Said::Constant, item.ident.line());
        visit::visit_item_static(self, item);
    }

    fn visit_impl_item_const(&mut self, item: &'ast ImplItemConst) {
        self.uttered(Said::Constant, item.ident.line());
        visit::visit_impl_item_const(self, item);
    }

    fn visit_trait_item_const(&mut self, item: &'ast TraitItemConst) {
        self.uttered(Said::Constant, item.ident.line());
        visit::visit_trait_item_const(self, item);
    }

    fn visit_expr_lit(&mut self, literal: &'ast ExprLit) {
        let written = literal.lit.stated().item(Kind::Type).marking(Mark::Written);
        let speaker = self.speaking(Part::Body).clone();
        let stated = Claim::new(speaker, Relation::Names(Anchor::Known), written, literal.line());
        self.heard.spoken.gathering(vec![stated]);
    }

    fn visit_block(&mut self, block: &'ast Block) {
        let last = block.stmts.len().checked_sub(1);
        let dropped = block.stmts.iter().enumerate().filter_map(|(at, statement)| match statement {
            Stmt::Expr(branching @ (Expr::If(_) | Expr::Match(_)), closed) => {
                (closed.is_some() || Some(at) != last).then(|| branching.line())
            }
            _ => None,
        });
        let heard = dropped.map(|line| Utterance { said: Said::Dropped, line });
        self.heard.said.gathering(heard.collect());
        self.inside(|listener| visit::visit_block(listener, block));
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        self.inside(|listener| visit::visit_expr(listener, expr));
    }

    fn visit_expr_if(&mut self, branch: &'ast ExprIf) {
        visit::visit_expr_if(self, branch);
        match branch.else_branch {
            Some(_) => {}
            None => self.uttered(Said::Unanswered, branch.if_token.line()),
        }
    }

    fn visit_expr_loop(&mut self, looped: &'ast ExprLoop) {
        self.uttered(Said::Looped(Looping::Loop), looped.loop_token.line());
        visit::visit_expr_loop(self, looped);
    }

    fn visit_expr_for_loop(&mut self, looped: &'ast ExprForLoop) {
        self.uttered(Said::Looped(Looping::For), looped.for_token.line());
        visit::visit_expr_for_loop(self, looped);
    }

    fn visit_expr_while(&mut self, looped: &'ast ExprWhile) {
        self.uttered(Said::Looped(Looping::While), looped.while_token.line());
        visit::visit_expr_while(self, looped);
    }

    fn visit_expr_assign(&mut self, assign: &'ast ExprAssign) {
        self.local(Assigned::from(&*assign.left), Said::Assigned, assign.eq_token.line());
        visit::visit_expr_assign(self, assign);
    }

    fn visit_expr_binary(&mut self, binary: &'ast ExprBinary) {
        let target = match binary.op {
            BinOp::AddAssign(_)
            | BinOp::SubAssign(_)
            | BinOp::MulAssign(_)
            | BinOp::DivAssign(_)
            | BinOp::RemAssign(_)
            | BinOp::BitXorAssign(_)
            | BinOp::BitAndAssign(_)
            | BinOp::BitOrAssign(_)
            | BinOp::ShlAssign(_)
            | BinOp::ShrAssign(_) => Assigned::from(&*binary.left),
            _ => Assigned::Held,
        };
        self.local(target, Said::Compounded, binary.op.line());
        visit::visit_expr_binary(self, binary);
    }

    fn visit_lifetime_param(&mut self, parameter: &'ast LifetimeParam) {
        let Word { named, line } = Word::from(&parameter.lifetime.ident);
        let lettered = Text::from(&named).as_ref().chars().nth(1).is_none().then_some(named);
        lettered.map_or_default(|letter| self.uttered(Said::Lettered(letter), line));
        visit::visit_lifetime_param(self, parameter);
    }

    fn visit_type_trait_object(&mut self, object: &'ast TypeTraitObject) {
        object.dyn_token.map_or_default(|keyword| self.uttered(Said::Erased, keyword.line()));
        visit::visit_type_trait_object(self, object);
    }

    fn visit_type_path(&mut self, typed: &'ast TypePath) {
        let spelling = match (self.part, self.reading) {
            (Part::Body, Reading::Written) => Some(Spelling::from(&typed.path)),
            (Part::Signature, _) | (Part::Body, Reading::Quoted) => None,
        };
        let lone = spelling.filter(|spelled| spelled.names.len() == 1);
        let speaker = self.speaking(self.part);
        let named = lone.and_then(|spelled| self.naming(&spelled, Kind::Type, speaker, Relation::Names));
        self.told(Vec::from_iter(named));
        visit::visit_type_path(self, typed);
    }

    fn visit_path(&mut self, path: &'ast Path) {
        let qualified = Some(Spelling::from(path)).filter(|spelling| match (self.reading, spelling.rooting) {
            (Reading::Quoted, Rooting::Global) => false,
            (Reading::Written, _) | (Reading::Quoted, Rooting::Relative) => spelling.names.len() > 1,
        });
        let speaker = self.speaking(self.part);
        let named = qualified.and_then(|spelling| self.naming(&spelling, Kind::Term, speaker, Relation::Names));
        self.told(Vec::from_iter(named));
        visit::visit_path(self, path);
    }

    fn visit_vis_restricted(&mut self, _: &'ast VisRestricted) {}

    fn visit_attribute(&mut self, attribute: &'ast RawAttribute) {
        match self.reading {
            Reading::Written => self.attributed(Attribute::from(attribute)),
            Reading::Quoted => {}
        }
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        self.visit_path(&invocation.path);
        let called = invocation.path.get_ident().and_then(|called| Named::told(called).known());
        let conditional = called.filter(|known| *known == Known::Cfg);
        conditional.map_or_default(|known| self.uttered(Said::Attributed(known), invocation.bang_token.line()));
        let outer = mem::replace(&mut self.reading, Reading::Quoted);
        let quoted = (outer == Reading::Written).then(|| Quoted::from(invocation));
        quoted.map_or_default(|read| self.quoted(read));
        Expansion::from(invocation).walk(self);
        self.reading = outer;
    }
}
