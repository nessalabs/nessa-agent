use crate::application::{Inspected, MergeRefusal};
use crate::domain::WriterId;
use std::collections::{BTreeMap, VecDeque};
use yrs::block::{
    BLOCK_ITEM_DELETED_REF_NUMBER, BLOCK_ITEM_STRING_REF_NUMBER, HAS_ORIGIN, HAS_PARENT_SUB,
    HAS_RIGHT_ORIGIN,
};
use yrs::encoding::read::{Cursor, Read};

pub(super) const ROOT: &str = "markdown";

const CONTENT: u8 = 0b0001_1111;
const PARENT_IS_ROOT: u32 = 1;

type Place = (u32, u32);

struct Item {
    needs: [Option<Place>; 2],
    end: u32,
}

#[derive(Default)]
struct Writes {
    next: u32,
    items: VecDeque<Item>,
}

pub(super) fn scan(change: &[u8], known: impl Fn(u32) -> u32) -> Result<Inspected, MergeRefusal> {
    let mut reader = Reader(Cursor::new(change));
    let mut clients: BTreeMap<u32, Writes> = BTreeMap::new();
    let mut seen = Inspected::default();
    for _ in 0..reader.number()? {
        let items = reader.number()?;
        let client = reader.number()?;
        let mut clock = reader.number()?;
        let has = known(client);
        if clock > has {
            return Err(MergeRefusal::MissingChanges);
        }
        let mut writes = Writes {
            next: has,
            items: VecDeque::new(),
        };
        let mut adds = false;
        for _ in 0..items {
            let (needs, length, bytes) = reader.item()?;
            clock = clock.checked_add(length).ok_or(MergeRefusal::Malformed)?;
            if clock > has {
                adds = true;
                seen.added_bytes += bytes;
                writes.items.push_back(Item { needs, end: clock });
            }
        }
        if adds {
            seen.writers.push(WriterId::new(client));
        }
        if clients.insert(client, writes).is_some() {
            return Err(MergeRefusal::Malformed);
        }
    }
    settle(&mut clients, &known)?;
    let reached = |client: u32| {
        clients
            .get(&client)
            .map_or_else(|| known(client), |w| w.next)
    };
    for _ in 0..reader.number()? {
        let client = reader.number()?;
        for _ in 0..reader.number()? {
            let start = reader.number()?;
            let length = reader.number()?;
            let end = start.checked_add(length).ok_or(MergeRefusal::Malformed)?;
            if length == 0 {
                return Err(MergeRefusal::Malformed);
            }
            if end > reached(client) {
                return Err(MergeRefusal::MissingChanges);
            }
        }
    }
    if reader.0.has_content() {
        return Err(MergeRefusal::Malformed);
    }
    Ok(seen)
}

pub(super) fn scan_state(have: &[u8]) -> Result<(), MergeRefusal> {
    let mut reader = Reader(Cursor::new(have));
    for _ in 0..reader.number()? {
        reader.place()?;
    }
    if reader.0.has_content() {
        return Err(MergeRefusal::Malformed);
    }
    Ok(())
}

fn settle(
    clients: &mut BTreeMap<u32, Writes>,
    known: &impl Fn(u32) -> u32,
) -> Result<(), MergeRefusal> {
    let mut ready: VecDeque<u32> = clients.keys().copied().collect();
    let mut waiting: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    while let Some(client) = ready.pop_front() {
        let mut writes = clients.remove(&client).unwrap_or_default();
        while let Some(item) = writes.items.front() {
            let missing = item.needs.iter().flatten().find(|(other, clock)| {
                let reached = if *other == client {
                    writes.next
                } else {
                    clients.get(other).map_or_else(|| known(*other), |w| w.next)
                };
                *clock >= reached
            });
            if let Some((other, _)) = missing {
                waiting.entry(*other).or_default().push(client);
                break;
            }
            writes.next = item.end;
            writes.items.pop_front();
            ready.extend(waiting.remove(&client).into_iter().flatten());
        }
        clients.insert(client, writes);
    }
    if clients.values().any(|writes| !writes.items.is_empty()) {
        return Err(MergeRefusal::MissingChanges);
    }
    Ok(())
}

struct Reader<'a>(Cursor<'a>);

impl Reader<'_> {
    fn number(&mut self) -> Result<u32, MergeRefusal> {
        let number: u64 = self.0.read_var().map_err(|_| MergeRefusal::Malformed)?;
        u32::try_from(number).map_err(|_| MergeRefusal::Malformed)
    }

    fn text(&mut self) -> Result<&str, MergeRefusal> {
        self.0.read_string().map_err(|_| MergeRefusal::Malformed)
    }

    fn place(&mut self) -> Result<Place, MergeRefusal> {
        Ok((self.number()?, self.number()?))
    }

    fn item(&mut self) -> Result<([Option<Place>; 2], u32, usize), MergeRefusal> {
        let info = self.0.read_u8().map_err(|_| MergeRefusal::Malformed)?;
        let content = info & CONTENT;
        if info & HAS_PARENT_SUB != 0
            || (content != BLOCK_ITEM_DELETED_REF_NUMBER && content != BLOCK_ITEM_STRING_REF_NUMBER)
        {
            return Err(MergeRefusal::OtherContent);
        }
        let left = (info & HAS_ORIGIN != 0).then(|| self.place()).transpose()?;
        let right = (info & HAS_RIGHT_ORIGIN != 0)
            .then(|| self.place())
            .transpose()?;
        if left.is_none()
            && right.is_none()
            && (self.number()? != PARENT_IS_ROOT || self.text()? != ROOT)
        {
            return Err(MergeRefusal::OtherContent);
        }
        let (length, bytes) = if content == BLOCK_ITEM_DELETED_REF_NUMBER {
            (self.number()?, 0)
        } else {
            let text = self.text()?;
            let units = u32::try_from(text.encode_utf16().count());
            (units.map_err(|_| MergeRefusal::Malformed)?, text.len())
        };
        if length == 0 {
            return Err(MergeRefusal::Malformed);
        }
        Ok(([left, right], length, bytes))
    }
}
