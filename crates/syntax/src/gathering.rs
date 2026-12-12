use std::collections::BTreeMap;

use file_ports::{Kind, Location, Text};
use invariants::Ignoring;
use machine::{Boxed, Driven, Edge, File, List, Next, Read, Refusal, Resolve, Stat, State};
use newtype::Wrapping;
use variant_ports::Enumerated;

use crate::ignored::Ignored;
use crate::tree::{Holding, Parent, Rooted, Tree};

#[derive(Debug)]
pub struct Gathering;

#[derive(Clone, Debug, Default)]
pub struct Sought {
    pub trees: Vec<Location>,
    pub folders: Vec<Location>,
    pub files: Vec<Location>,
}

#[derive(Debug)]
pub(crate) struct Entry {
    path: Location,
    parent: Parent,
}

#[derive(Next, Debug)]
pub enum Walked<K: Edge<Holding>>
where
    K::Next: Driven,
{
    Reading(Reading<K>),
    Listing(Boxed<Listing<K>>),
}

#[derive(State, Debug)]
#[state(Next = Walked<K>, by = Gathering::resolving)]
pub struct Resolving<K: Edge<Holding>>
where
    K::Next: Driven,
{
    #[asks]
    resolves: Vec<Resolve>,
    #[asks]
    lists: Vec<List>,
    joined: Vec<Location>,
    files: Vec<Location>,
    then: K,
}

#[derive(State, Debug)]
#[state(Next = Kinding<K>, by = Gathering::listing)]
pub struct Listing<K: Edge<Holding>>
where
    K::Next: Driven,
{
    #[asks]
    lists: Vec<List>,
    #[asks]
    manifests: Vec<Stat>,
    reads: Vec<Location>,
    roots: BTreeMap<Location, Result<Location, Refusal>>,
    then: K,
}

#[derive(State, Debug)]
#[state(Next = Walked<K>, by = Gathering::kinding)]
pub struct Kinding<K: Edge<Holding>>
where
    K::Next: Driven,
{
    #[asks]
    kinds: Vec<Stat>,
    entries: Vec<Entry>,
    reads: Vec<Location>,
    roots: BTreeMap<Location, Result<Location, Refusal>>,
    then: K,
}

#[derive(State, Debug)]
#[state(Next = K::Next, by = Gathering::reading)]
pub struct Reading<K: Edge<Holding>>
where
    K::Next: Driven,
{
    #[asks]
    texts: Vec<Read>,
    reads: Vec<Location>,
    roots: BTreeMap<Location, Result<Location, Refusal>>,
    then: K,
}

impl Gathering {
    pub fn begun<K: Edge<Holding>>(working: &Location, sought: Sought, then: K) -> Resolving<K>
    where
        K::Next: Driven,
    {
        let Sought { trees, folders, files } = sought;
        let joined: Vec<Location> = trees.iter().map(|given| working.join(given)).collect();
        let resolves = joined.iter().map(|path| Resolve(File::new(path.clone()))).collect();
        let lists = folders.into_iter().map(|folder| List(File::new(folder))).collect();
        Resolving { resolves, lists, joined, files, then }
    }

    fn resolving<K: Edge<Holding>>(
        state: Resolving<K>,
        resolved: Vec<Result<File, Refusal>>,
        listed: Vec<Result<Vec<File>, Refusal>>,
    ) -> Walked<K>
    where
        K::Next: Driven,
    {
        let Resolving { joined, files, then, .. } = state;
        let found = resolved.into_iter().map(|each| each.map(|file| file.inner().clone()));
        let roots: BTreeMap<Location, Result<Location, Refusal>> =
            joined.into_iter().map(|path| path.normalized()).zip(found).collect();
        let tops: Vec<Location> =
            roots.values().filter_map(|root| root.as_ref().ignoring(Ignored::Unresolved)).cloned().collect();
        let above = tops.iter().flat_map(|top| top.ancestors().skip(1).map(|directory| directory.join(Tree::MANIFEST)));
        let rooted = tops.iter().flat_map(|top| Rooted::VARIANTS.iter().map(|document| top.join(document.as_ref())));
        let flat = listed
            .into_iter()
            .filter_map(|entries| entries.ignoring(Ignored::Unlisted))
            .flatten()
            .map(|file| file.inner().clone());
        let reads = above.chain(rooted).chain(flat).chain(files).collect();
        Gathering::walked(&tops, reads, roots, then)
    }

    fn walked<K: Edge<Holding>>(
        directories: &[Location],
        reads: Vec<Location>,
        roots: BTreeMap<Location, Result<Location, Refusal>>,
        then: K,
    ) -> Walked<K>
    where
        K::Next: Driven,
    {
        match directories.first() {
            Some(_entering) => Walked::Listing(Boxed::new(Listing {
                lists: directories.iter().map(|directory| List(File::new(directory.clone()))).collect(),
                manifests: directories
                    .iter()
                    .map(|directory| Stat(File::new(directory.join(Tree::MANIFEST))))
                    .collect(),
                reads,
                roots,
                then,
            })),
            None => Walked::Reading(Reading {
                texts: reads.iter().map(|path| Read(File::new(path.clone()))).collect(),
                reads,
                roots,
                then,
            }),
        }
    }

    fn listing<K: Edge<Holding>>(
        state: Listing<K>,
        listed: Vec<Result<Vec<File>, Refusal>>,
        manifested: Vec<Kind>,
    ) -> Kinding<K>
    where
        K::Next: Driven,
    {
        let Listing { reads, roots, then, .. } = state;
        let entries: Vec<Entry> = listed
            .into_iter()
            .zip(manifested)
            .flat_map(|(entries, manifest)| {
                let parent = if manifest == Kind::File { Parent::Package } else { Parent::Plain };
                let found = entries.ignoring(Ignored::Unlisted).unwrap_or_default();
                found.into_iter().map(move |entry| Entry { path: entry.inner().clone(), parent })
            })
            .collect();
        let kinds = entries.iter().map(|entry| Stat(File::new(entry.path.clone()))).collect();
        Kinding { kinds, entries, reads, roots, then }
    }

    fn kinding<K: Edge<Holding>>(state: Kinding<K>, kinded: Vec<Kind>) -> Walked<K>
    where
        K::Next: Driven,
    {
        let Kinding { entries, reads, roots, then, .. } = state;
        let each: Vec<(Entry, Kind)> = entries.into_iter().zip(kinded).collect();
        let directories: Vec<Location> = each
            .iter()
            .filter(|(_entry, kind)| *kind == Kind::Directory)
            .filter_map(|(entry, _kind)| Tree::entering(&entry.path, entry.parent).cloned())
            .collect();
        let sources = each
            .iter()
            .filter(|(_entry, kind)| *kind == Kind::File)
            .filter_map(|(entry, _kind)| Tree::source(&entry.path).cloned());
        Gathering::walked(&directories, reads.into_iter().chain(sources).collect(), roots, then)
    }

    fn reading<K: Edge<Holding>>(state: Reading<K>, read: Vec<Result<Text, Refusal>>) -> K::Next
    where
        K::Next: Driven,
    {
        let Reading { reads, roots, then, .. } = state;
        let texts = reads.into_iter().zip(read).filter(|(_path, text)| *text != Err(Refusal::Missing));
        then.take(Holding::found(texts.map(|(path, text)| (path.normalized(), text)).collect(), roots))
    }
}
