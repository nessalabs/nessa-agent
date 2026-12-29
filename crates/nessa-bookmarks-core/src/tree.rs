use std::ops::Range;

use crate::places::{deep_enough, landing};

pub trait Holds {
    fn is_folder(&self) -> bool;
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Node<Id, What> {
    pub id: Id,
    pub folder: Option<Id>,
    pub what: What,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Place<'a, Id> {
    pub folder: Option<&'a Id>,
    pub before: Option<&'a Id>,
}

impl<Id> Clone for Place<'_, Id> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Id> Copy for Place<'_, Id> {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub bookmarks: usize,
    pub folders: usize,
    pub deep: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Refusal {
    NotFound,
    FolderNotFound,
    NotInThatFolder,
    InsideItself,
    TooDeep,
    Taken,
    BookmarksFull,
    FoldersFull,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Tree<Id, What> {
    nodes: Vec<Node<Id, What>>,
}

impl<Id, What> Default for Tree<Id, What> {
    fn default() -> Self {
        Self { nodes: Vec::new() }
    }
}

impl<Id: Clone + Eq, What: Holds> Tree<Id, What> {
    pub fn read(
        nodes: impl IntoIterator<Item = Node<Id, What>>,
        limits: &Limits,
    ) -> Result<Self, Refusal> {
        let mut tree = Self::default();
        for node in nodes {
            let place = Place {
                folder: node.folder.as_ref(),
                before: None,
            };
            let last = tree.nodes.len();
            if tree.add(node.id.clone(), node.what, place, limits)? != last {
                return Err(Refusal::NotInThatFolder);
            }
        }
        Ok(tree)
    }

    pub fn nodes(&self) -> &[Node<Id, What>] {
        &self.nodes
    }

    pub fn get(&self, id: &Id) -> Option<&Node<Id, What>> {
        self.at(id).map(|at| &self.nodes[at])
    }

    pub fn with(&self, id: &Id) -> &[Node<Id, What>] {
        self.at(id).map_or(&[], |at| &self.nodes[self.block(at)])
    }

    pub fn next_to(&self, id: &Id) -> Option<&Id> {
        let at = self.at(id)?;
        let next = self.nodes.get(self.block(at).end)?;
        (next.folder == self.nodes[at].folder).then_some(&next.id)
    }

    pub fn add(
        &mut self,
        id: Id,
        what: What,
        place: Place<'_, Id>,
        limits: &Limits,
    ) -> Result<usize, Refusal> {
        if self.at(&id).is_some() {
            return Err(Refusal::Taken);
        }
        let folder = what.is_folder();
        let held = self
            .nodes
            .iter()
            .filter(|node| node.what.is_folder() == folder);
        let (most, full) = if folder {
            (limits.folders, Refusal::FoldersFull)
        } else {
            (limits.bookmarks, Refusal::BookmarksFull)
        };
        if held.count() >= most {
            return Err(full);
        }
        let at = self.spot(place)?;
        if !deep_enough(self.depth(place.folder), usize::from(folder), limits.deep) {
            return Err(Refusal::TooDeep);
        }
        let folder = place.folder.cloned();
        self.nodes.insert(at, Node { id, folder, what });
        Ok(at)
    }

    pub fn change(&mut self, id: &Id, what: What) -> Result<What, Refusal> {
        let at = self.at(id).ok_or(Refusal::NotFound)?;
        Ok(std::mem::replace(&mut self.nodes[at].what, what))
    }

    pub fn place(&mut self, id: &Id, place: Place<'_, Id>, limits: &Limits) -> Result<(), Refusal> {
        let from = self.at(id).ok_or(Refusal::NotFound)?;
        let block = self.block(from);
        if let Some(folder) = place.folder {
            let inside = self.at(folder).is_some_and(|at| block.contains(&at));
            if inside {
                return Err(Refusal::InsideItself);
            }
        }
        let to = self.spot(place)?;
        let tall = self.height(block.clone());
        if !deep_enough(self.depth(place.folder), tall, limits.deep) {
            return Err(Refusal::TooDeep);
        }
        let at = landing(block.start, block.len(), to).ok_or(Refusal::InsideItself)?;
        self.nodes[from].folder = place.folder.cloned();
        let moved: Vec<_> = self.nodes.drain(block).collect();
        self.nodes.splice(at..at, moved);
        Ok(())
    }

    pub fn delete(&mut self, id: &Id) -> Result<Vec<Node<Id, What>>, Refusal> {
        let at = self.at(id).ok_or(Refusal::NotFound)?;
        let block = self.block(at);
        Ok(self.nodes.drain(block).collect())
    }

    fn at(&self, id: &Id) -> Option<usize> {
        self.nodes.iter().position(|node| &node.id == id)
    }

    fn block(&self, at: usize) -> Range<usize> {
        let mut open = vec![&self.nodes[at].id];
        let mut end = at + 1;
        while let Some(folder) = self.nodes.get(end).and_then(|node| node.folder.as_ref()) {
            let Some(level) = open.iter().position(|id| *id == folder) else {
                break;
            };
            open.truncate(level + 1);
            open.push(&self.nodes[end].id);
            end += 1;
        }
        at..end
    }

    fn height(&self, block: Range<usize>) -> usize {
        let above = self.depth(self.nodes[block.start].folder.as_ref());
        let folders = self.nodes[block]
            .iter()
            .filter(|node| node.what.is_folder());
        let deepest = folders.map(|node| self.depth(Some(&node.id))).max();
        deepest.map_or(0, |deepest| deepest - above)
    }

    fn depth<'a>(&'a self, mut folder: Option<&'a Id>) -> usize {
        let mut depth = 0;
        while let Some(node) = folder.and_then(|id| self.get(id)) {
            depth += 1;
            folder = node.folder.as_ref();
        }
        depth
    }

    fn spot(&self, place: Place<'_, Id>) -> Result<usize, Refusal> {
        let end = match place.folder {
            None => self.nodes.len(),
            Some(folder) => {
                let at = self.at(folder).ok_or(Refusal::FolderNotFound)?;
                if !self.nodes[at].what.is_folder() {
                    return Err(Refusal::FolderNotFound);
                }
                self.block(at).end
            }
        };
        let Some(before) = place.before else {
            return Ok(end);
        };
        let at = self.at(before).ok_or(Refusal::NotInThatFolder)?;
        if self.nodes[at].folder.as_ref() != place.folder {
            return Err(Refusal::NotInThatFolder);
        }
        Ok(at)
    }
}
