use std::fs;
use std::path::{Path, PathBuf};

use nessa_messages::{same_address, Address, Behind};

use crate::messages::open;
use crate::picture;

const BOOK: &str = "AddressBook-v22.abcddb";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Contact {
    pub name: String,
    pub also: String,
    pub addresses: Vec<Address>,
    pub cards: Vec<Card>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Card {
    pub book: PathBuf,
    pub row: i64,
}

impl Contact {
    pub(crate) fn has(&self, address: &str) -> bool {
        self.addresses
            .iter()
            .any(|own| same_address(&own.address, address))
    }

    pub(crate) fn is_called(&self, words: &str) -> bool {
        let named = format!("{} {}", self.name, self.also).to_lowercase();
        words
            .to_lowercase()
            .split_whitespace()
            .all(|word| named.contains(word))
    }
}

#[derive(Default)]
pub(crate) struct Contacts(pub(crate) Vec<Contact>);

impl Contacts {
    pub(crate) fn name_of(&self, address: &str) -> Option<&str> {
        let mut found = self.0.iter().filter(|contact| contact.has(address));
        let first = found.next()?;
        found
            .all(|other| other.name == first.name)
            .then_some(first.name.as_str())
    }

    pub(crate) fn behind(&self, address: &str) -> Behind {
        let found: Vec<_> = self.0.iter().filter(|one| one.has(address)).collect();
        let mut names: Vec<_> = found.iter().map(|one| one.name.clone()).collect();
        names.sort();
        names.dedup();
        let mut cards = found.iter().flat_map(|one| &one.cards);
        let picture = (names.len() == 1).then(|| cards.find_map(picture::of));
        Behind {
            names,
            picture: picture.flatten(),
        }
    }

    pub(crate) fn read(folder: &Path) -> rusqlite::Result<Self> {
        let mut all: Vec<Contact> = Vec::new();
        for book in books(folder) {
            for contact in in_book(&book)? {
                let known = all.iter_mut().find(|known| {
                    known.name == contact.name
                        && contact.addresses.iter().any(|one| known.has(&one.address))
                });
                match known {
                    Some(known) => {
                        let new = contact.addresses.into_iter();
                        let new: Vec<_> = new.filter(|one| !known.has(&one.address)).collect();
                        known.addresses.extend(new);
                        known.cards.extend(contact.cards);
                    }
                    None => all.push(contact),
                }
            }
        }
        Ok(Self(all))
    }
}

fn books(folder: &Path) -> Vec<PathBuf> {
    let sources = fs::read_dir(folder.join("Sources"));
    let mut books: Vec<_> = sources
        .into_iter()
        .flatten()
        .flatten()
        .map(|source| source.path().join(BOOK))
        .collect();
    books.sort();
    books.insert(0, folder.join(BOOK));
    books.retain(|book| book.exists());
    books
}

fn in_book(path: &Path) -> rusqlite::Result<Vec<Contact>> {
    let book = open(path)?;
    let mut people = book
        .prepare("select Z_PK, ZFIRSTNAME, ZLASTNAME, ZNICKNAME, ZORGANIZATION from ZABCDRECORD")?;
    let mut addresses = book.prepare(
        "select ZFULLNUMBER, ZLABEL from ZABCDPHONENUMBER where ZOWNER = ?1 and ZFULLNUMBER is not null
         union all
         select ZADDRESS, ZLABEL from ZABCDEMAILADDRESS where ZOWNER = ?1 and ZADDRESS is not null",
    )?;
    let mut contacts = Vec::new();
    let mut rows = people.query([])?;
    while let Some(row) = rows.next()? {
        let part = |column| row.get::<_, Option<String>>(column);
        let (nickname, company) = (part(3)?, part(4)?);
        let full = [part(1)?, part(2)?].into_iter().flatten();
        let full = full.filter(|part| !part.is_empty()).collect::<Vec<_>>();
        let name = [Some(full.join(" ")), nickname.clone(), company.clone()]
            .into_iter()
            .flatten()
            .find(|name| !name.trim().is_empty());
        let Some(name) = name else { continue };
        let card = Card {
            book: path.to_owned(),
            row: row.get(0)?,
        };
        let own = addresses.query_map([card.row], |row| {
            Ok(Address {
                address: row.get(0)?,
                label: row.get::<_, Option<String>>(1)?.map(plain_label),
            })
        })?;
        let addresses = own.collect::<Result<Vec<_>, _>>()?;
        if addresses.is_empty() {
            continue;
        }
        let also = [nickname, company].into_iter().flatten();
        contacts.push(Contact {
            name,
            also: also.collect::<Vec<_>>().join(" "),
            addresses,
            cards: vec![card],
        });
    }
    Ok(contacts)
}

fn plain_label(label: String) -> String {
    let inner = label.strip_prefix("_$!<");
    let inner = inner.and_then(|label| label.strip_suffix(">!$_"));
    inner.unwrap_or(&label).to_lowercase()
}
