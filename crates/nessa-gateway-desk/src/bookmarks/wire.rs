use nessa_bookmarks::application::{Answer, ChangeProblem, Kept};
use nessa_bookmarks::domain::{
    Item, ItemId, Node, Refusal, Refused as Why, Step, MAX_ADDRESS_CHARACTERS, MAX_FOLDERS_DEEP,
    MAX_ID_CHARACTERS, MAX_NAME_CHARACTERS, MAX_STEPS,
};
use nessa_contract_desk::limits;
use nessa_contract_desk::methods::BookmarksChangeError;
use nessa_contract_desk::shapes::{
    BookmarkHeld, BookmarkItem, BookmarkStep, BookmarkStepKind, BookmarksChangeResult,
    BookmarksFollowed, BookmarksListResult,
};
use nessa_gateway_frame::Refused;
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

const _: () = {
    assert!(limits::MAX_BOOKMARK_STEPS == MAX_STEPS);
    assert!(limits::MAX_BOOKMARK_FOLDERS_DEEP == MAX_FOLDERS_DEEP);
    assert!(limits::MAX_BOOKMARK_ID_CHARACTERS == MAX_ID_CHARACTERS);
    assert!(limits::MAX_BOOKMARK_NAME_CHARACTERS == MAX_NAME_CHARACTERS);
    assert!(limits::MAX_BOOKMARK_ADDRESS_CHARACTERS == MAX_ADDRESS_CHARACTERS);
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unreadable {
    pub step: Option<usize>,
}

fn item(node: &Node<ItemId, Item>) -> BookmarkItem {
    BookmarkItem {
        item_id: node.id.as_str().into(),
        name: node.what.name().into(),
        url: node.what.url().map(Into::into),
        folder_id: node.folder.as_ref().map(|folder| folder.as_str().into()),
    }
}

fn sent_bytes(item: &BookmarkItem) -> usize {
    serde_json::to_vec(item).map_or(LISTED_ROOM_BYTES, |bytes| bytes.len() + 1)
}

fn part(kept: &Kept, from: usize, room: usize) -> Vec<BookmarkItem> {
    let mut left = room;
    let mut items = Vec::new();
    for node in kept.bookmarks.nodes().iter().skip(from) {
        let item = item(node);
        let bytes = sent_bytes(&item);
        if bytes > left && !items.is_empty() {
            break;
        }
        left = left.saturating_sub(bytes);
        items.push(item);
    }
    items
}

pub fn page(
    kept: &Kept,
    after: Option<&str>,
    room: usize,
) -> Result<BookmarksListResult, SharedRefusal> {
    let from = match after {
        None => 0,
        Some(after) => {
            let (revision, from) = after.split_once('.').ok_or(SharedRefusal::InvalidRequest)?;
            let number = |text: &str| {
                let read = text.parse::<u64>();
                read.map_err(|_| SharedRefusal::InvalidRequest)
            };
            if number(revision)? != kept.revision {
                let revision = Some(kept.revision);
                return Err(SharedRefusal::RevisionMoved { revision });
            }
            usize::try_from(number(from)?).map_err(|_| SharedRefusal::InvalidRequest)?
        }
    };
    let items = part(kept, from, room);
    let read = from.saturating_add(items.len());
    let more = read < kept.bookmarks.nodes().len();
    Ok(BookmarksListResult {
        revision: kept.revision,
        items,
        next: more.then(|| format!("{}.{read}", kept.revision)),
    })
}

pub(super) fn parts(kept: &Kept) -> Vec<BookmarksFollowed> {
    let (mut parts, mut read) = (Vec::new(), 0);
    while parts.is_empty() || read < kept.bookmarks.nodes().len() {
        let items = part(kept, read, LISTED_ROOM_BYTES);
        read += items.len();
        parts.push(BookmarksFollowed {
            revision: kept.revision,
            items,
        });
    }
    parts
}

fn step(step: BookmarkStep) -> Option<Step> {
    let named = |id: Option<String>| match id {
        Some(id) => ItemId::new(id).map(Some),
        None => Some(None),
    };
    let id = ItemId::new(step.item_id)?;
    let placed = step.folder_id.is_some() || step.before_id.is_some();
    match step.kind {
        BookmarkStepKind::Add => {
            let name = step.name?;
            let item = match &step.url {
                Some(url) => Item::page(&name, url),
                None => Item::folder(&name),
            };
            Some(Step::Add {
                id,
                item: item.ok()?,
                folder: named(step.folder_id)?,
                before: named(step.before_id)?,
            })
        }
        BookmarkStepKind::Rename if !placed && step.url.is_none() => Some(Step::Rename {
            id,
            name: step.name?,
        }),
        BookmarkStepKind::Move if step.name.is_none() && step.url.is_none() => Some(Step::Move {
            id,
            folder: named(step.folder_id)?,
            before: named(step.before_id)?,
        }),
        BookmarkStepKind::Delete if !placed && step.name.is_none() && step.url.is_none() => {
            Some(Step::Delete { id })
        }
        _ => None,
    }
}

pub fn steps(asked: Vec<BookmarkStep>) -> Result<Vec<Step>, Unreadable> {
    if !(1..=MAX_STEPS).contains(&asked.len()) {
        return Err(Unreadable { step: None });
    }
    let steps = asked.into_iter().enumerate();
    steps
        .map(|(at, asked)| step(asked).ok_or(Unreadable { step: Some(at) }))
        .collect()
}

pub fn changed(done: Answer) -> BookmarksChangeResult {
    let held = done.held.into_iter().map(|(asked, kept)| BookmarkHeld {
        item_id: asked.as_str().into(),
        kept_id: kept.as_str().into(),
    });
    BookmarksChangeResult {
        revision: done.revision,
        held: held.collect(),
    }
}

pub fn refusal(why: ChangeProblem) -> (Refused<BookmarksChangeError>, Option<usize>) {
    let shared = |refusal| (Refused::Shared(refusal), None);
    match why {
        ChangeProblem::Refused(Why::Name { at }) => {
            (Refused::Shared(SharedRefusal::InvalidRequest), Some(at))
        }
        ChangeProblem::Refused(Why::Step { at, why }) => {
            let code = match why {
                Refusal::NotFound => BookmarksChangeError::BookmarkNotFound,
                Refusal::FolderNotFound => BookmarksChangeError::BookmarkFolderNotFound,
                Refusal::NotInThatFolder => BookmarksChangeError::BookmarkPlaceGone,
                Refusal::InsideItself => BookmarksChangeError::BookmarkInsideItself,
                Refusal::TooDeep => BookmarksChangeError::BookmarkTooDeep,
                Refusal::Taken => BookmarksChangeError::BookmarkIdTaken,
                Refusal::BookmarksFull => BookmarksChangeError::BookmarksFull,
                Refusal::FoldersFull => BookmarksChangeError::BookmarkFoldersFull,
            };
            (Refused::Because(code), Some(at))
        }
        ChangeProblem::RevisionMoved { now } => shared(SharedRefusal::RevisionMoved {
            revision: Some(now),
        }),
        ChangeProblem::RequestReused => shared(SharedRefusal::RequestReused),
        ChangeProblem::Unavailable(why) => {
            tracing::warn!(%why, "bookmarks could not be changed");
            shared(SharedRefusal::Unavailable)
        }
    }
}
