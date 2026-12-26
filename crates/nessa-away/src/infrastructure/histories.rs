use crate::{application::Histories, domain::AwayError};
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::SessionStorage;
use nessa_session_store::{
    HistoryCopyError, HistoryMark, HistoryPiece, HistoryReader, HistoryWriter,
};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    path::Path,
    sync::Arc,
};

const HISTORY: &str = "history";
const PIECE: usize = 1024 * 1024;
const LONGEST_UNIT: u32 = 256 * 1024 * 1024;

pub struct StoredHistories {
    storage: Arc<dyn SessionStorage>,
}

impl StoredHistories {
    pub fn new(storage: Arc<dyn SessionStorage>) -> Self {
        Self { storage }
    }
}

fn session(chat: &str) -> Result<SessionId, AwayError> {
    SessionId::new(chat).map_err(|error| AwayError::History(format!("{error:?}")))
}

fn history(error: HistoryCopyError) -> AwayError {
    AwayError::History(error.to_string())
}

fn file(error: io::Error) -> AwayError {
    match error.kind() {
        io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData | io::ErrorKind::NotFound => {
            AwayError::History(format!("the carried history is damaged: {error}"))
        }
        _ => AwayError::Record(error.to_string()),
    }
}

fn write_unit(to: &mut impl Write, unit: &[u8]) -> io::Result<()> {
    let len = u32::try_from(unit.len())
        .ok()
        .filter(|len| (1..=LONGEST_UNIT).contains(len))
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
    if len > LONGEST_UNIT {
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

fn is_whole(at: &Path) -> io::Result<bool> {
    let mut from = BufReader::new(File::open(at)?);
    let mut mark = HistoryMark::default();
    while let Some(unit) = read_unit(&mut from)? {
        mark = mark.and(&unit);
    }
    Ok(read_end(&mut from)? == mark)
}

#[async_trait]
impl Histories for StoredHistories {
    async fn pack(&self, chat: &str, folder: &Path) -> Result<(), AwayError> {
        let at = folder.join(HISTORY);
        if at.exists() {
            return Ok(());
        }
        let root = folder.parent().unwrap_or(folder);
        fs::create_dir_all(folder).map_err(file)?;
        let mut packed = tempfile::NamedTempFile::new_in(root).map_err(file)?;
        let mut reader = HistoryReader::open(self.storage.as_ref(), session(chat)?)
            .await
            .map_err(history)?;
        let mut to = BufWriter::new(packed.as_file_mut());
        loop {
            let piece = reader.next_piece(PIECE).await.map_err(history)?;
            for unit in &piece.units {
                write_unit(&mut to, unit).map_err(file)?;
            }
            if piece.last {
                break;
            }
        }
        write_end(&mut to, reader.mark()).map_err(file)?;
        to.into_inner()
            .map_err(|error| file(error.into_error()))?
            .sync_all()
            .map_err(file)?;
        packed.persist(at).map_err(|error| file(error.error))?;
        Ok(())
    }

    async fn unpack(&self, chat: &str, folder: &Path) -> Result<(), AwayError> {
        let at = folder.join(HISTORY);
        if !is_whole(&at).map_err(file)? {
            return Err(file(io::ErrorKind::InvalidData.into()));
        }
        let mut writer = HistoryWriter::open(self.storage.as_ref(), session(chat)?)
            .await
            .map_err(history)?;
        let mut from = BufReader::new(File::open(at).map_err(file)?);
        let mut mark = HistoryMark::default();
        while mark.units < writer.mark().units {
            let Some(unit) = read_unit(&mut from).map_err(file)? else {
                return Err(history(HistoryCopyError::DoesNotFollow));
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
                match read_unit(&mut from).map_err(file)? {
                    None => last = true,
                    Some(unit) => {
                        bytes += unit.len();
                        mark = mark.and(&unit);
                        piece.units.push(unit);
                    }
                }
            }
            piece.last = last;
            writer.add(&piece).await.map_err(history)?;
        }
        Ok(())
    }
}
