use std::io::{self, Write};
use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::{de::DeserializeOwned, Serialize};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::app_link::{Build, LinkFile};

pub const MAX_LINE: u64 = 64 * 1024;

pub async fn write_line<W, T>(writer: &mut W, value: &T) -> io::Result<()>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let mut line = serde_json::to_vec(value).map_err(io::Error::other)?;
    line.push(b'\n');
    writer.write_all(&line).await?;
    writer.flush().await
}

pub async fn read_line<R, T>(reader: &mut R) -> io::Result<Option<T>>
where
    R: AsyncBufRead + Unpin,
    T: DeserializeOwned,
{
    let mut line = Vec::new();
    let read = reader.take(MAX_LINE).read_until(b'\n', &mut line).await?;
    if read == 0 {
        return Ok(None);
    }
    if line.last() != Some(&b'\n') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "a line from the other Nessa app was cut off or too long",
        ));
    }
    serde_json::from_slice(&line)
        .map(Some)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub async fn bind_loopback() -> io::Result<TcpListener> {
    TcpListener::bind(("127.0.0.1", 0)).await
}

pub async fn connect_loopback(port: u16) -> io::Result<TcpStream> {
    TcpStream::connect(("127.0.0.1", port)).await
}

pub fn new_token() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn new_session() -> io::Result<u64> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(u64::from_le_bytes(bytes))
}

pub fn write_link_file(path: &Path, link: &LinkFile) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "link file has no parent"))?;
    nessa_local_storage::create_directory(parent)?;
    let mut temporary = nessa_local_storage::PrivateTempFile::new_in(parent)?;
    temporary
        .as_file_mut()
        .write_all(&serde_json::to_vec(link).map_err(io::Error::other)?)?;
    temporary.as_file_mut().flush()?;
    temporary.persist(path)
}

pub fn read_link_file(path: &Path) -> io::Result<LinkFile> {
    let mut file = nessa_local_storage::open(path, nessa_local_storage::OpenMode::Read)?;
    let mut raw = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(&mut file, MAX_LINE), &mut raw)?;
    serde_json::from_slice(&raw).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub fn build_of(executable: &Path) -> io::Result<Build> {
    let metadata = std::fs::metadata(executable)?;
    let modified = metadata
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?;
    Ok(Build {
        length: metadata.len(),
        modified_seconds: modified.as_secs(),
        modified_nanos: modified.subsec_nanos(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_link::{NessaState, ToNessa, ToPanel};

    fn recorded(setups_recorded: u64) -> ToPanel {
        ToPanel::State {
            state: NessaState {
                setups_recorded,
                ..NessaState::unconnected()
            },
        }
    }
    use tokio::io::BufReader;

    #[tokio::test]
    async fn lines_arrive_whole_and_in_order() {
        let (near, far) = tokio::io::duplex(1024);
        let (_, mut writer) = tokio::io::split(near);
        let (reader, _) = tokio::io::split(far);
        let mut reader = BufReader::new(reader);
        for id in [1, 2, 3] {
            write_line(
                &mut writer,
                &ToPanel::State {
                    state: NessaState {
                        setups_recorded: id,
                        ..NessaState::unconnected()
                    },
                },
            )
            .await
            .unwrap();
        }
        drop(writer);
        let mut seen = Vec::new();
        while let Some(message) = read_line::<_, ToPanel>(&mut reader).await.unwrap() {
            seen.push(message);
        }
        assert_eq!(seen, vec![recorded(1), recorded(2), recorded(3),]);
    }

    #[tokio::test]
    async fn an_endless_or_cut_line_is_refused() {
        let endless = vec![b'x'; MAX_LINE as usize + 10];
        let mut reader = BufReader::new(endless.as_slice());
        assert!(read_line::<_, ToNessa>(&mut reader).await.is_err());
        let mut cut = BufReader::new(&br#"{"kind":"openWindow"}"#[..]);
        assert!(read_line::<_, ToNessa>(&mut cut).await.is_err());
    }

    #[test]
    fn the_link_file_reads_back_and_is_private() {
        let root = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let path = root.path().join("panel-link.json");
        let link = LinkFile {
            port: 4242,
            token: new_token().unwrap(),
        };
        write_link_file(&path, &link).unwrap();
        assert_eq!(read_link_file(&path).unwrap(), link);
        assert_eq!(link.token.len(), 64);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn a_rebuilt_executable_is_another_build() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("nessa-panel");
        std::fs::write(&path, b"one").unwrap();
        let first = build_of(&path).unwrap();
        std::fs::write(&path, b"second").unwrap();
        assert_ne!(build_of(&path).unwrap(), first);
    }
}
