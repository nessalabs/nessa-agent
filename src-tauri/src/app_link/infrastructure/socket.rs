use std::io;

use serde::{de::DeserializeOwned, Serialize};
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
};
use tokio::net::{TcpListener, TcpStream};

pub use crate::app_link::MAX_LINE;
use crate::app_link::{LinkListener, LinkNetwork, LinkStream, Pending};

pub async fn write_line<W, T>(writer: &mut W, value: &T) -> io::Result<()>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let mut line = serde_json::to_vec(value).map_err(io::Error::other)?;
    line.push(b'\n');
    if line.len() as u64 > MAX_LINE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a line for the other Nessa app is longer than it reads",
        ));
    }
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

pub async fn expect_line<R, T>(reader: &mut R, wait: std::time::Duration) -> io::Result<T>
where
    R: AsyncBufRead + Unpin,
    T: DeserializeOwned,
{
    nessa_timer::clock::timeout(wait, read_line::<_, T>(reader))
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??
        .ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))
}

pub struct Loopback;

struct LoopbackListener(TcpListener);

fn stream(tcp: TcpStream) -> LinkStream {
    let (reader, writer) = tcp.into_split();
    LinkStream {
        reader: Box::new(BufReader::new(reader)),
        writer: Box::new(writer),
    }
}

impl LinkNetwork for Loopback {
    fn dial(&self, port: u16) -> Pending<'_, LinkStream> {
        Box::pin(async move { TcpStream::connect(("127.0.0.1", port)).await.map(stream) })
    }

    fn listen(&self) -> Pending<'_, Box<dyn LinkListener>> {
        Box::pin(async move {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
            Ok(Box::new(LoopbackListener(listener)) as Box<dyn LinkListener>)
        })
    }
}

impl LinkListener for LoopbackListener {
    fn port(&self) -> u16 {
        self.0.local_addr().map_or(0, |address| address.port())
    }

    fn accept(&mut self) -> Pending<'_, LinkStream> {
        Box::pin(async move { self.0.accept().await.map(|(tcp, _)| stream(tcp)) })
    }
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
    async fn loopback_carries_lines_both_ways() {
        let mut listener = Loopback.listen().await.unwrap();
        let port = listener.port();
        let (dialled, accepted) = tokio::join!(Loopback.dial(port), listener.accept());
        let mut near = dialled.unwrap();
        let mut far = accepted.unwrap();
        write_line(&mut near.writer, &recorded(7)).await.unwrap();
        assert_eq!(
            read_line::<_, ToPanel>(&mut far.reader).await.unwrap(),
            Some(recorded(7))
        );
    }

    #[tokio::test]
    async fn a_line_too_long_to_read_is_not_written() {
        let mut written = Vec::new();
        let long = ToPanel::UpdateFailed {
            reason: "x".repeat(MAX_LINE as usize),
        };
        assert!(write_line(&mut written, &long).await.is_err());
        assert!(written.is_empty());
    }

    #[tokio::test]
    async fn an_endless_or_cut_line_is_refused() {
        let endless = vec![b'x'; MAX_LINE as usize + 10];
        let mut reader = BufReader::new(endless.as_slice());
        assert!(read_line::<_, ToNessa>(&mut reader).await.is_err());
        let mut cut = BufReader::new(&br#"{"kind":"openWindow"}"#[..]);
        assert!(read_line::<_, ToNessa>(&mut cut).await.is_err());
    }
}
