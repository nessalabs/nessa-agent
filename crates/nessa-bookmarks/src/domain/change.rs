use std::collections::HashMap;

use nessa_bookmarks_core::{Place, Refusal};

use super::item::{Bookmarks, Item, ItemId, LIMITS};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Add {
        id: ItemId,
        item: Item,
        folder: Option<ItemId>,
        before: Option<ItemId>,
    },
    Rename {
        id: ItemId,
        name: String,
    },
    Move {
        id: ItemId,
        folder: Option<ItemId>,
        before: Option<ItemId>,
    },
    Delete {
        id: ItemId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Before {
    pub id: ItemId,
    pub folder: Option<ItemId>,
    pub next: Option<ItemId>,
    pub item: Item,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stepped {
    pub step: Step,
    pub before: Vec<Before>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    pub bookmarks: Bookmarks,
    pub held: Vec<(ItemId, ItemId)>,
    pub steps: Vec<Stepped>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Step { at: usize, why: Refusal },
    Name { at: usize },
}

struct Changing {
    bookmarks: Bookmarks,
    held: HashMap<ItemId, ItemId>,
    told: Vec<(ItemId, ItemId)>,
}

impl Changing {
    fn known(&self, id: ItemId) -> ItemId {
        self.held.get(&id).cloned().unwrap_or(id)
    }

    fn known_place(&self, folder: Option<ItemId>, before: Option<ItemId>) -> Spot {
        Spot {
            folder: folder.map(|id| self.known(id)),
            before: before.map(|id| self.known(id)),
        }
    }

    fn before(&self, id: &ItemId) -> Vec<Before> {
        let nodes = self.bookmarks.with(id).iter();
        nodes
            .map(|node| Before {
                id: node.id.clone(),
                folder: node.folder.clone(),
                next: self.bookmarks.next_to(&node.id).cloned(),
                item: node.what.clone(),
            })
            .collect()
    }

    fn address(&self, item: &Item) -> Option<ItemId> {
        let url = item.url()?;
        let mut nodes = self.bookmarks.nodes().iter();
        let held = nodes.find(|node| node.what.url() == Some(url))?;
        Some(held.id.clone())
    }

    fn step(&mut self, step: Step) -> Result<Vec<Before>, Why> {
        match step {
            Step::Add {
                id,
                item,
                folder,
                before,
            } => {
                if self.bookmarks.get(&id).is_some() || self.held.contains_key(&id) {
                    return Err(Refusal::Taken.into());
                }
                if let Some(there) = self.address(&item) {
                    self.told.push((id.clone(), there.clone()));
                    self.held.insert(id, there);
                    return Ok(Vec::new());
                }
                let spot = self.known_place(folder, before);
                self.bookmarks.add(id, item, spot.place(), &LIMITS)?;
                Ok(Vec::new())
            }
            Step::Rename { id, name } => {
                let id = self.known(id);
                let node = self.bookmarks.get(&id).ok_or(Refusal::NotFound)?;
                let item = node.what.renamed(&name).map_err(|_| Why::Name)?;
                let mut before = self.before(&id);
                before.truncate(1);
                self.bookmarks.change(&id, item)?;
                Ok(before)
            }
            Step::Move { id, folder, before } => {
                let id = self.known(id);
                let spot = self.known_place(folder, before);
                let mut was = self.before(&id);
                was.truncate(1);
                self.bookmarks.place(&id, spot.place(), &LIMITS)?;
                Ok(was)
            }
            Step::Delete { id } => {
                let id = self.known(id);
                let before = self.before(&id);
                self.bookmarks.delete(&id)?;
                Ok(before)
            }
        }
    }
}

struct Spot {
    folder: Option<ItemId>,
    before: Option<ItemId>,
}

impl Spot {
    fn place(&self) -> Place<'_, ItemId> {
        Place {
            folder: self.folder.as_ref(),
            before: self.before.as_ref(),
        }
    }
}

enum Why {
    Name,
    Refused(Refusal),
}

impl From<Refusal> for Why {
    fn from(why: Refusal) -> Self {
        Self::Refused(why)
    }
}

pub fn change(from: &Bookmarks, steps: Vec<Step>) -> Result<Changed, Refused> {
    let mut now = Changing {
        bookmarks: from.clone(),
        held: HashMap::new(),
        told: Vec::new(),
    };
    let mut done = Vec::with_capacity(steps.len());
    for (at, step) in steps.into_iter().enumerate() {
        let before = now.step(step.clone()).map_err(|why| match why {
            Why::Name => Refused::Name { at },
            Why::Refused(why) => Refused::Step { at, why },
        })?;
        done.push(Stepped { step, before });
    }
    Ok(Changed {
        bookmarks: now.bookmarks,
        held: now.told,
        steps: done,
    })
}
