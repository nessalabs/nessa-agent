use crate::{
    decide_folder_move, decide_name, decide_new_folder, decide_place, Arrangement, FolderSeen,
    NameFacts, PlaceFacts, Refusal, MAX_FOLDERS,
};

const FOLDERS: usize = 4;

type Forest = [Option<Option<usize>>; FOLDERS];

fn ends(forest: &Forest, from: usize) -> bool {
    let mut at = Some(from);
    for _ in 0..FOLDERS {
        match at {
            None => return true,
            Some(folder) => match forest[folder] {
                None => return false,
                Some(inside) => at = inside,
            },
        }
    }
    at.is_none()
}

fn sound(forest: &Forest) -> bool {
    let mut folder = 0;
    while folder < FOLDERS {
        if forest[folder].is_some() && !ends(forest, folder) {
            return false;
        }
        folder += 1;
    }
    true
}

fn any_folder() -> Option<usize> {
    let folder: Option<usize> = kani::any();
    kani::assume(folder.is_none_or(|folder| folder < FOLDERS));
    folder
}

fn any_forest() -> Forest {
    let forest: Forest = [
        kani::any::<bool>().then(any_folder),
        kani::any::<bool>().then(any_folder),
        kani::any::<bool>().then(any_folder),
        kani::any::<bool>().then(any_folder),
    ];
    kani::assume(sound(&forest));
    forest
}

#[kani::proof]
#[kani::unwind(19)]
fn proof_folder_001() {
    let mut forest = any_forest();
    let moved = kani::any_where(|moved: &usize| *moved < FOLDERS);
    let into = any_folder();
    let decision = decide_folder_move(
        |folder| forest[folder],
        (0..FOLDERS).filter(|folder| forest[*folder].is_some()),
        moved,
        into,
        false,
    );
    match decision {
        Arrangement::Change => {
            forest[moved] = Some(into);
            assert!(sound(&forest));
        }
        Arrangement::Refused(Refusal::FolderLoop) => {
            forest[moved] = Some(into);
            assert!(!sound(&forest));
        }
        Arrangement::Refused(Refusal::NotFound) => assert!(forest[moved].is_none()),
        Arrangement::Refused(Refusal::FolderGone) => {
            assert!(into.is_some_and(|into| forest[into].is_none()));
        }
        _ => unreachable!(),
    }
    kani::cover!(decision == Arrangement::Change && into.is_some());
    kani::cover!(decision == Arrangement::Refused(Refusal::FolderLoop) && into != Some(moved));
}

#[kani::proof]
#[kani::unwind(19)]
fn proof_folder_008() {
    let forest = any_forest();
    let into = any_folder();
    let owned: u64 = kani::any();
    let there = into.is_none_or(|into| forest[into].is_some());
    let decision = decide_new_folder(|folder| forest[folder], owned, into);
    kani::cover!(decision == Arrangement::Change && into.is_some());
    kani::cover!(decision == Arrangement::Refused(Refusal::FolderGone));
    kani::cover!(decision == Arrangement::Refused(Refusal::FoldersFull));
    match decision {
        Arrangement::Change => assert!(there && owned < MAX_FOLDERS),
        Arrangement::Refused(Refusal::FolderGone) => assert!(!there),
        Arrangement::Refused(Refusal::FoldersFull) => assert!(there && owned >= MAX_FOLDERS),
        _ => unreachable!(),
    }
}

#[kani::proof]
fn proof_folder_006() {
    let facts: PlaceFacts = kani::any();
    if matches!(
        decide_place(facts),
        Arrangement::Change | Arrangement::Unchanged
    ) {
        assert!(facts.there);
        assert!(matches!(facts.folder, FolderSeen::No | FolderSeen::There));
    }
    kani::cover!(decide_place(facts) == Arrangement::Change);
}

#[kani::proof]
fn proof_folder_005() {
    let facts: NameFacts = kani::any();
    if decide_name(facts) == Arrangement::Change {
        assert!(facts.there && facts.as_read && facts.same_kind);
        assert!(!facts.same_name);
    }
    kani::cover!(decide_name(facts) == Arrangement::Change);
}
