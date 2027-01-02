use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use nessa_messages::{Picture, PictureKind};
use rusqlite::OptionalExtension;

use crate::contacts::Card;
use crate::messages::open;

const LARGEST: u32 = 256 * 1024;
const APART: &str = ".AddressBook-v22_SUPPORT/_EXTERNAL_DATA";
const HERE: u8 = 1;
const ELSEWHERE: u8 = 2;

pub(crate) fn of(card: &Card) -> Option<Picture> {
    let kept = kept(card).unwrap_or_else(|error| {
        tracing::warn!(%error, "a contact's picture could not be read");
        None
    });
    shown(match kept?.split_first()? {
        (&HERE, picture) => picture.to_vec(),
        (&ELSEWHERE, name) => in_file(&apart(&card.book, name)?)?,
        _ => return None,
    })
}

fn kept(card: &Card) -> rusqlite::Result<Option<Vec<u8>>> {
    let picture = open(&card.book)?
        .query_row(
            "select ZTHUMBNAILIMAGEDATA from ZABCDRECORD
             where Z_PK = ?1 and length(ZTHUMBNAILIMAGEDATA) <= ?2",
            (card.row, LARGEST + 1),
            |row| row.get(0),
        )
        .optional()?;
    Ok(picture.flatten())
}

fn apart(book: &Path, name: &[u8]) -> Option<PathBuf> {
    let name = std::str::from_utf8(name).ok()?.trim_end_matches('\0');
    let plain = |one: char| one.is_ascii_hexdigit() || one == '-';
    let named = !name.is_empty() && name.chars().all(plain);
    named.then(|| book.with_file_name(APART).join(name))
}

fn in_file(path: &Path) -> Option<Vec<u8>> {
    let mut picture = Vec::new();
    let file = File::open(path).ok()?;
    file.take(u64::from(LARGEST) + 1)
        .read_to_end(&mut picture)
        .ok()?;
    (picture.len() <= LARGEST as usize).then_some(picture)
}

fn shown(bytes: Vec<u8>) -> Option<Picture> {
    let kind = if bytes.starts_with(b"\xff\xd8\xff") {
        PictureKind::Jpeg
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        PictureKind::Png
    } else {
        return None;
    };
    Some(Picture { kind, bytes })
}
