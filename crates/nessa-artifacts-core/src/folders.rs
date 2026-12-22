use crate::{Refusal, MAX_FOLDERS, MAX_FOLDER_DEPTH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrangement {
    Unchanged,
    Change,
    Refused(Refusal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WayUp {
    depth: u32,
    from_passed: Option<u32>,
}

fn way_up<K: Copy + PartialEq>(
    inside: &impl Fn(K) -> Option<Option<K>>,
    from: K,
    passing: Option<K>,
) -> Option<WayUp> {
    let mut way = WayUp {
        depth: 0,
        from_passed: None,
    };
    let mut at = Some(from);
    while let Some(folder) = at {
        at = inside(folder)?;
        way.depth += 1;
        if passing == Some(folder) && way.from_passed.is_none() {
            way.from_passed = Some(way.depth);
        }
        if way.depth > MAX_FOLDER_DEPTH {
            return Some(way);
        }
    }
    Some(way)
}

pub fn decide_new_folder<K: Copy + PartialEq>(
    inside: impl Fn(K) -> Option<Option<K>>,
    owned: u64,
    into: Option<K>,
) -> Arrangement {
    let depth = match into.map(|into| way_up(&inside, into, None)) {
        None => 0,
        Some(Some(way)) => way.depth,
        Some(None) => return Arrangement::Refused(Refusal::FolderGone),
    };
    if owned >= MAX_FOLDERS || depth >= MAX_FOLDER_DEPTH {
        return Arrangement::Refused(Refusal::FoldersFull);
    }
    Arrangement::Change
}

pub fn levels_held<K: Copy + PartialEq>(
    inside: impl Fn(K) -> Option<Option<K>>,
    folders: impl IntoIterator<Item = K>,
    of: K,
) -> u32 {
    folders
        .into_iter()
        .filter_map(|folder| way_up(&inside, folder, Some(of))?.from_passed)
        .max()
        .unwrap_or(0)
}

pub fn decide_folder_move<K: Copy + PartialEq>(
    inside: impl Fn(K) -> Option<Option<K>>,
    folders: impl IntoIterator<Item = K>,
    moved: K,
    into: Option<K>,
    same_place: bool,
) -> Arrangement {
    if inside(moved).is_none() {
        return Arrangement::Refused(Refusal::NotFound);
    }
    if same_place {
        return Arrangement::Unchanged;
    }
    let depth = match into.map(|into| way_up(&inside, into, Some(moved))) {
        None => 0,
        Some(None) => return Arrangement::Refused(Refusal::FolderGone),
        Some(Some(WayUp {
            from_passed: Some(_),
            ..
        })) => return Arrangement::Refused(Refusal::FolderLoop),
        Some(Some(way)) => way.depth,
    };
    if depth + levels_held(&inside, folders, moved) > MAX_FOLDER_DEPTH {
        return Arrangement::Refused(Refusal::FoldersFull);
    }
    Arrangement::Change
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum FolderSeen {
    No,
    Gone,
    OtherOwner,
    There,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct PlaceFacts {
    pub there: bool,
    pub same_place: bool,
    pub folder: FolderSeen,
}

pub fn decide_place(facts: PlaceFacts) -> Arrangement {
    if !facts.there {
        return Arrangement::Refused(Refusal::NotFound);
    }
    match facts.folder {
        FolderSeen::Gone => Arrangement::Refused(Refusal::FolderGone),
        FolderSeen::OtherOwner => Arrangement::Refused(Refusal::OtherOwner),
        FolderSeen::No | FolderSeen::There if facts.same_place => Arrangement::Unchanged,
        FolderSeen::No | FolderSeen::There => Arrangement::Change,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct NameFacts {
    pub there: bool,
    pub change: u64,
    pub expected: u64,
    pub same_kind: bool,
    pub same_name: bool,
}

pub fn decide_name(facts: NameFacts) -> Arrangement {
    if !facts.there {
        Arrangement::Refused(Refusal::NotFound)
    } else if facts.change != facts.expected {
        Arrangement::Refused(Refusal::Stale)
    } else if !facts.same_kind {
        Arrangement::Refused(Refusal::KindChanged)
    } else if facts.same_name {
        Arrangement::Unchanged
    } else {
        Arrangement::Change
    }
}
