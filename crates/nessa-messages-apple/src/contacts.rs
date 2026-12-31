use std::path::{Path, PathBuf};
use std::{fs, io};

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
pub(crate) struct Contacts(Vec<Contact>);

impl Contacts {
    pub(crate) fn named(&self) -> impl Iterator<Item = &Contact> {
        self.0.iter().filter(|contact| !contact.name.is_empty())
    }

    pub(crate) fn name_of(&self, address: &str) -> Option<&str> {
        let mut found = self.named().filter(|contact| contact.has(address));
        let first = found.next()?;
        found
            .all(|other| other.name == first.name)
            .then_some(first.name.as_str())
    }

    pub(crate) fn behind(&self, address: &str) -> Behind {
        let found: Vec<_> = self.0.iter().filter(|one| one.has(address)).collect();
        let shown = |one: &&Contact| match one.name.as_str() {
            "" => address.to_owned(),
            name => name.to_owned(),
        };
        let mut names: Vec<_> = found.iter().map(shown).collect();
        names.sort();
        names.dedup();
        let mut cards = found.iter().flat_map(|one| &one.cards);
        let picture = (names.len() == 1).then(|| cards.find_map(picture::of));
        Behind {
            names,
            picture: picture.flatten(),
        }
    }

    pub(crate) fn read(folder: &Path) -> Result<Self, String> {
        let mut all: Vec<Contact> = Vec::new();
        for book in books(folder).map_err(|error| error.to_string())? {
            for contact in in_book(&book).map_err(|error| error.to_string())? {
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

fn books(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut sources = match fs::read_dir(folder.join("Sources")) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        sources => sources?
            .map(|source| Ok(source?.path()))
            .collect::<io::Result<Vec<_>>>()?,
    };
    sources.sort();
    let mut books = Vec::new();
    for source in [vec![folder.to_owned()], sources].concat() {
        let book = source.join(BOOK);
        if book.try_exists()? {
            books.push(book);
        }
    }
    Ok(books)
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
            .find(|name| !name.trim().is_empty())
            .unwrap_or_default();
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
