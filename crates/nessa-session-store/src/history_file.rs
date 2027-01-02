use super::history_copy::{
    HistoryCopyError, HistoryMark, HistoryPiece, HistoryReader, HistoryWriter, PAGE_BYTES,
};
use nessa_agent_domain::agent_execution::sessions::{ProviderContext, SessionId};
use nessa_agent_ports::agent_execution::sessions::{storage::SessionStorage, SessionChange};
use nessa_local_storage::PrivateTempFile;
use nessa_session_records::snapshot;
use std::{
    fmt,
    fs::File,
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::Path,
};

const HISTORY: &str = "history";
const PIECE: usize = 1024 * 1024;

/// Why a history could not be packed into a folder or taken from one.
#[derive(Debug)]
pub enum HistoryFileError {
    /// The history itself can't be read, or does not follow what is there.
    History(HistoryCopyError),
    /// The file is missing, cut short or changed.
    Damaged(io::Error),
    /// The disk refused.
    Disk(io::Error),
}
impl fmt::Display for HistoryFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::History(error) => error.fmt(f),
            Self::Damaged(error) => write!(f, "the carried history is damaged: {error}"),
            Self::Disk(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for HistoryFileError {}
impl From<HistoryCopyError> for HistoryFileError {
    fn from(error: HistoryCopyError) -> Self {
        Self::History(error)
    }
}
impl From<io::Error> for HistoryFileError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData | io::ErrorKind::NotFound => {
                Self::Damaged(error)
            }
            _ => Self::Disk(error),
        }
    }
}

fn write_unit(to: &mut impl Write, unit: &[u8]) -> io::Result<()> {
    let len = u32::try_from(unit.len())
        .ok()
        .filter(|_| (1..=PAGE_BYTES).contains(&unit.len()))
        .ok_or(io::ErrorKind::InvalidData)?;
    to.write_all(&len.to_be_bytes())?;
    to.write_all(unit)
}

fn write_end(to: &mut impl Write, mark: HistoryMark) -> io::Result<()> {
    to.write_all(&0_u32.to_be_bytes())?;
    to.write_all(&mark.units.to_be_bytes())?;
    to.write_all(&mark.digest)
}

fn read_unit(from: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0; 4];
    from.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len);
    if len == 0 {
        return Ok(None);
    }
    if len as usize > PAGE_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut unit = Vec::new();
    from.take(len.into()).read_to_end(&mut unit)?;
    if unit.len() != len as usize {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(Some(unit))
}

fn read_end(from: &mut impl Read) -> io::Result<HistoryMark> {
    let mut units = [0; 8];
    from.read_exact(&mut units)?;
    let mut digest = [0; 32];
    from.read_exact(&mut digest)?;
    Ok(HistoryMark {
        units: u64::from_be_bytes(units),
        digest,
    })
}

fn opened_as(unit: &[u8], session: &SessionId) -> Result<Vec<u8>, HistoryCopyError> {
    let mut changes = snapshot::decode_semantic_batch(unit, &ProviderContext::Absent)?;
    if snapshot::encode_semantic_batch(&changes)? != unit {
        return Err(HistoryCopyError::Unreadable);
    }
    let Some(SessionChange::Opened { id, .. }) = changes.first_mut() else {
        return Err(HistoryCopyError::Unreadable);
    };
    *id = session.clone();
    Ok(snapshot::encode_semantic_batch(&changes)?)
}

struct PackedUnits {
    from: BufReader<File>,
    opens_as: Option<SessionId>,
}
impl PackedUnits {
    fn next(&mut self) -> Result<Option<Vec<u8>>, HistoryFileError> {
        let unit = read_unit(&mut self.from)?;
        let Some(session) = self.opens_as.take() else {
            return Ok(unit);
        };
        let opened = unit.map(|unit| opened_as(&unit, &session)).transpose()?;
        Ok(opened)
    }
}

fn is_whole_file(file: &mut File) -> io::Result<bool> {
    file.seek(SeekFrom::Start(0))?;
    let mut from = BufReader::new(&*file);
    let mut mark = HistoryMark::default();
    while let Some(unit) = read_unit(&mut from)? {
        mark = mark.and(&unit);
    }
    if read_end(&mut from)? != mark {
        return Ok(false);
    }
    let mut trailing = [0u8; 1];
    Ok(from.read(&mut trailing)? == 0)
}

/// Pack all of `session`'s history from `storage` into one file in `folder`,
/// which it makes. A history that was packed there before stays as it is. The
/// file appears whole or not at all.
///
/// # Errors
/// The history can't be read or something writes it now, or the disk refused.
pub async fn pack_history(
    storage: &dyn SessionStorage,
    session: SessionId,
    folder: &Path,
) -> Result<(), HistoryFileError> {
    let at = folder.join(HISTORY);
    match File::open(&at) {
        Ok(mut existing) => {
            if is_whole_file(&mut existing)? {
                return Ok(());
            }
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "existing history file is damaged",
            )
            .into());
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    nessa_local_storage::create_directory(folder)?;
    let mut reader = HistoryReader::open(storage, session).await?;
    let mut temp = PrivateTempFile::new_in(folder)?;
    {
        let mut to = BufWriter::new(temp.as_file_mut());
        loop {
            let piece = reader.next_piece(PIECE).await?;
            for unit in &piece.units {
                write_unit(&mut to, unit)?;
            }
            if piece.last {
                break;
            }
        }
        write_end(&mut to, reader.mark())?;
        to.flush()?;
    }
    temp.as_file().sync_all()?;
    temp.persist(&at)?;
    Ok(())
}

/// Add to `storage` what [`pack_history`] packed into `folder` and `session`
/// does not have yet. The whole file is checked first, so a damaged one adds
/// nothing.
///
/// # Errors
/// The file is missing or damaged, the history in `storage` is not its
/// beginning, or something writes that history now.
pub async fn unpack_history(
    storage: &dyn SessionStorage,
    session: SessionId,
    folder: &Path,
) -> Result<(), HistoryFileError> {
    take_in(storage, session, folder, None).await
}

/// Like [`unpack_history`], for a history that another session packed: it goes
/// on in `session`, and only the ID it opens with changes. The file is checked
/// as its sender packed it. Doing it again adds nothing, and a longer history
/// of the same beginning adds what is new. A long history is added in pieces,
/// so one that fails or stops partway keeps the pieces before it: do it again
/// or erase `session`.
///
/// # Errors
/// As for [`unpack_history`], when the history was packed by another record
/// version, and when `session` holds a history of its own.
pub async fn unpack_history_as(
    storage: &dyn SessionStorage,
    session: SessionId,
    folder: &Path,
) -> Result<(), HistoryFileError> {
    let opens_as = Some(session.clone());
    take_in(storage, session, folder, opens_as).await
}

async fn take_in(
    storage: &dyn SessionStorage,
    session: SessionId,
    folder: &Path,
    opens_as: Option<SessionId>,
) -> Result<(), HistoryFileError> {
    let at = folder.join(HISTORY);
    let mut file = File::open(&at)?;
    if !is_whole_file(&mut file)? {
        return Err(io::Error::from(io::ErrorKind::InvalidData).into());
    }
    file.seek(SeekFrom::Start(0))?;
    let mut writer = HistoryWriter::open(storage, session).await?;
    let mut packed = PackedUnits {
        from: BufReader::new(file),
        opens_as,
    };
    let mut mark = HistoryMark::default();
    while mark.units < writer.mark().units {
        let Some(unit) = packed.next()? else {
            return Err(HistoryCopyError::DoesNotFollow.into());
        };
        mark = mark.and(&unit);
    }
    let mut last = false;
    while !last {
        let mut piece = HistoryPiece {
            after: mark,
            units: Vec::new(),
            last: false,
        };
        let mut bytes = 0;
        while bytes < PIECE && !last {
            match packed.next()? {
                None => last = true,
                Some(unit) => {
                    bytes += unit.len();
                    mark = mark.and(&unit);
                    piece.units.push(unit);
                }
            }
        }
        piece.last = last;
        writer.add(&piece).await?;
    }
    Ok(())
}
