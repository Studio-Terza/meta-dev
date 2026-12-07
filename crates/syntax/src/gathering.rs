use std::collections::BTreeMap;

use file_ports::{Kind, Location, Text};
use invariants::Ignoring;
use machine::{Boxed, Driven, Edge, File, List, Next, Read, Refusal, Resolve, Stat, steps};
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
pub struct Entry {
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

#[steps]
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

    #[asks(resolves: Vec<Resolve>, lists: Vec<List>)]
    pub fn resolving<K: Edge<Holding>>(
        joined: Vec<Location>,
        files: Vec<Location>,
        then: K,
        resolved: Vec<Result<File, Refusal>>,
        listed: Vec<Result<Vec<File>, Refusal>>,
    ) -> Walked<K>
    where
        K::Next: Driven,
    {
        let found = resolved.into_iter().map(|each| each.map(File::into_inner));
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
            .map(File::into_inner);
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

    #[asks(lists: Vec<List>, manifests: Vec<Stat>)]
    pub fn listing<K: Edge<Holding>>(
        reads: Vec<Location>,
        roots: BTreeMap<Location, Result<Location, Refusal>>,
        then: K,
        listed: Vec<Result<Vec<File>, Refusal>>,
        manifested: Vec<Kind>,
    ) -> Kinding<K>
    where
        K::Next: Driven,
    {
        let entries: Vec<Entry> = listed
            .into_iter()
            .zip(manifested)
            .flat_map(|(entries, manifest)| {
                let parent = if manifest == Kind::File { Parent::Package } else { Parent::Plain };
                let found = entries.ignoring(Ignored::Unlisted).unwrap_or_default();
                found.into_iter().map(move |entry| Entry { path: entry.into_inner(), parent })
            })
            .collect();
        let kinds = entries.iter().map(|entry| Stat(File::new(entry.path.clone()))).collect();
        Kinding { kinds, entries, reads, roots, then }
    }

    #[asks(kinds: Vec<Stat>)]
    pub fn kinding<K: Edge<Holding>>(
        entries: Vec<Entry>,
        reads: Vec<Location>,
        roots: BTreeMap<Location, Result<Location, Refusal>>,
        then: K,
        kinded: Vec<Kind>,
    ) -> Walked<K>
    where
        K::Next: Driven,
    {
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

    #[asks(texts: Vec<Read>)]
    pub fn reading<K: Edge<Holding>>(
        reads: Vec<Location>,
        roots: BTreeMap<Location, Result<Location, Refusal>>,
        then: K,
        read: Vec<Result<Text, Refusal>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        let texts = reads.into_iter().zip(read).filter(|(_path, text)| *text != Err(Refusal::Missing));
        then.take(Holding::found(texts.map(|(path, text)| (path.normalized(), text)).collect(), roots))
    }
}
