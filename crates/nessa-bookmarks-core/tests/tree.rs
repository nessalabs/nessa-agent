use std::collections::{HashSet, VecDeque};

use nessa_bookmarks_core::{Holds, Limits, Node, Place, Refusal, Tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Folder,
    Page,
}

impl Holds for Kind {
    fn is_folder(&self) -> bool {
        *self == Self::Folder
    }
}

type Small = Tree<u8, Kind>;

const LIMITS: Limits = Limits {
    bookmarks: 2,
    folders: 3,
    deep: 2,
};
const IDS: [u8; 5] = [0, 1, 2, 3, 4];

fn depth(tree: &Small, id: u8) -> usize {
    let mut depth = 0;
    let mut at = Some(id);
    while let Some(node) = at.and_then(|id| tree.get(&id)) {
        depth += usize::from(node.what.is_folder());
        at = node.folder;
        assert!(depth <= IDS.len(), "a folder is inside itself: {tree:?}");
    }
    depth
}

fn order_of(tree: &Small, folder: Option<u8>, into: &mut Vec<u8>) {
    let inside = tree.nodes().iter().filter(|node| node.folder == folder);
    for node in inside {
        into.push(node.id);
        if node.what.is_folder() {
            order_of(tree, Some(node.id), into);
        }
    }
}

fn well_formed(tree: &Small) {
    let ids: Vec<u8> = tree.nodes().iter().map(|node| node.id).collect();
    let mut walked = Vec::new();
    order_of(tree, None, &mut walked);
    assert_eq!(ids, walked, "each folder is followed by what it holds");
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
    for id in &ids {
        assert!(depth(tree, *id) <= LIMITS.deep);
    }
    let count = |kind| tree.nodes().iter().filter(|node| node.what == kind).count();
    assert!(count(Kind::Page) <= LIMITS.bookmarks && count(Kind::Folder) <= LIMITS.folders);
    let again = Tree::read(tree.nodes().iter().cloned(), &LIMITS);
    assert_eq!(again.as_ref(), Ok(tree));
}

fn inside(tree: &Small, folder: Option<u8>, without: u8) -> Vec<u8> {
    let nodes = tree.nodes().iter();
    nodes
        .filter(|node| node.folder == folder && node.id != without)
        .map(|node| node.id)
        .collect()
}

fn placed_right(tree: &Small, before: &Small, id: u8, place: Place<'_, u8>) {
    let folder = place.folder.copied();
    let now = inside(tree, folder, u8::MAX);
    let mut want = inside(before, folder, id);
    let was = inside(before, folder, u8::MAX);
    let at = match place.before {
        None => want.len(),
        Some(next) if *next == id => was.iter().position(|each| *each == id).unwrap(),
        Some(next) => want.iter().position(|each| each == next).unwrap(),
    };
    want.insert(at, id);
    assert_eq!(now, want, "{before:?} {place:?}");
}

fn places() -> Vec<(Option<u8>, Option<u8>)> {
    let some: Vec<Option<u8>> = std::iter::once(None).chain(IDS.map(Some)).collect();
    let pairs = some
        .iter()
        .flat_map(|folder| some.iter().map(|next| (*folder, *next)));
    pairs.collect()
}

#[test]
fn spec_bookmarks_002_every_reachable_tree_is_whole() {
    let mut seen: HashSet<Small> = HashSet::from([Tree::default()]);
    let mut left: VecDeque<Small> = VecDeque::from([Tree::default()]);
    let mut refused: HashSet<Refusal> = HashSet::new();
    while let Some(tree) = left.pop_front() {
        let mut next = Vec::new();
        for id in IDS {
            for (folder, before) in places() {
                let place = Place {
                    folder: folder.as_ref(),
                    before: before.as_ref(),
                };
                let mut moved = tree.clone();
                match moved.place(&id, place, &LIMITS) {
                    Ok(()) => {
                        placed_right(&moved, &tree, id, place);
                        assert_eq!(moved.nodes().len(), tree.nodes().len());
                        next.push(moved);
                    }
                    Err(why) => {
                        assert_eq!(moved, tree, "a refusal changes nothing");
                        refused.insert(why);
                    }
                }
                for what in [Kind::Folder, Kind::Page] {
                    let mut added = tree.clone();
                    match added.add(id, what, place, &LIMITS) {
                        Ok(at) => {
                            assert_eq!(added.nodes()[at].id, id);
                            placed_right(&added, &tree, id, place);
                            next.push(added);
                        }
                        Err(why) => {
                            assert_eq!(added, tree, "a refusal changes nothing");
                            refused.insert(why);
                        }
                    }
                }
            }
            let mut without = tree.clone();
            let gone = without.with(&id).to_vec();
            if let Ok(deleted) = without.delete(&id) {
                assert_eq!(deleted, gone);
                assert_eq!(without.nodes().len() + deleted.len(), tree.nodes().len());
                next.push(without);
            }
        }
        for tree in next {
            if !seen.contains(&tree) {
                well_formed(&tree);
                seen.insert(tree.clone());
                left.push_back(tree);
            }
        }
    }
    assert!(seen.len() > 10_000, "{}", seen.len());
    assert_eq!(refused.len(), 8, "{refused:?}");
}

#[test]
fn spec_bookmarks_002_a_list_out_of_order_is_not_read() {
    let node = |id, folder, what| Node { id, folder, what };
    let split = vec![
        node(0, None, Kind::Folder),
        node(1, None, Kind::Folder),
        node(2, Some(0), Kind::Page),
    ];
    assert_eq!(Tree::read(split, &LIMITS), Err(Refusal::NotInThatFolder));
    let lost = vec![node(2, Some(0), Kind::Page)];
    assert_eq!(Tree::read(lost, &LIMITS), Err(Refusal::FolderNotFound));
}
