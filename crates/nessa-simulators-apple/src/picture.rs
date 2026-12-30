use nessa_simulators::application::{HelperFailure, Picture};
use serde::Deserialize;

#[derive(Clone, Deserialize)]
pub(crate) struct Asks {
    #[cfg(unix)]
    pub(crate) socket: std::path::PathBuf,
    #[cfg(unix)]
    pub(crate) request: String,
}

#[cfg(unix)]
mod unix {
    use std::{io, time::Duration};

    use async_trait::async_trait;
    use nessa_timer::clock;
    use tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::UnixStream,
    };

    use super::{Asks, HelperFailure, Picture};

    const OPEN_TIME: Duration = Duration::from_secs(30);
    const HEAD_BYTES: u64 = 16 * 1024;
    const WORDS_BYTES: u64 = 4 * 1024;
    const PACKET_BYTES: usize = 32 * 1024 * 1024;

    struct Packets(BufReader<UnixStream>);

    #[derive(serde::Deserialize)]
    struct Said {
        message: String,
    }

    async fn why(first: &str, stream: BufReader<UnixStream>) -> String {
        let mut body = Vec::new();
        let read = stream.take(WORDS_BYTES).read_to_end(&mut body).await;
        let said = read.ok().and_then(|_| serde_json::from_slice(&body).ok());
        said.map_or_else(
            || format!("serve-sim answered {}", first.trim()),
            |Said { message }| message,
        )
    }

    async fn begun(asks: &Asks) -> io::Result<Result<Packets, String>> {
        let mut stream = UnixStream::connect(&asks.socket).await?;
        stream.write_all(asks.request.as_bytes()).await?;
        let mut stream = BufReader::new(stream);
        let mut head = (&mut stream).take(HEAD_BYTES);
        let mut first = String::new();
        head.read_line(&mut first).await?;
        let mut line = String::new();
        loop {
            line.clear();
            if head.read_line(&mut line).await? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            if line == "\r\n" {
                break;
            }
        }
        match first.split(' ').nth(1) {
            Some("200") => Ok(Ok(Packets(stream))),
            _ => Ok(Err(why(&first, stream).await)),
        }
    }

    pub(crate) async fn open(asks: &Asks) -> Result<Box<dyn Picture>, HelperFailure> {
        let words = match clock::timeout(OPEN_TIME, begun(asks)).await {
            Ok(Ok(Ok(packets))) => return Ok(Box::new(packets)),
            Ok(Ok(Err(words))) => return Err(HelperFailure::Refused(words)),
            Ok(Err(error)) => format!("the picture could not be opened: {error}"),
            Err(_) => "the picture did not open in time".to_owned(),
        };
        Err(HelperFailure::NotDone(words))
    }

    impl Packets {
        async fn packet(&mut self) -> io::Result<Vec<u8>> {
            let length = self.0.read_u32().await? as usize;
            if length > PACKET_BYTES {
                return Err(io::Error::other(format!("a packet of {length} bytes")));
            }
            let mut packet = vec![0; length];
            self.0.read_exact(&mut packet).await?;
            Ok(packet)
        }
    }

    #[async_trait]
    impl Picture for Packets {
        async fn next(&mut self) -> Option<Vec<u8>> {
            match self.packet().await {
                Ok(packet) => Some(packet),
                Err(error) => {
                    tracing::info!(%error, "the picture of a simulator ended");
                    None
                }
            }
        }
    }
}

#[cfg(unix)]
pub(crate) use unix::open;

#[cfg(not(unix))]
pub(crate) async fn open(_: &Asks) -> Result<Box<dyn Picture>, HelperFailure> {
    Err(HelperFailure::NotDone("simulators need a Mac".to_owned()))
}
