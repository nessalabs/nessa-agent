//! Reading preamble frames off an async stream, for the relay and for a
//! gateway that serves through one. A frame is read exactly, so the first
//! TLS bytes after `Joined` stay on the stream for whoever reads next.
use super::{
    parse_body, parse_header, Credential, GatewayKey, RelayFrame, RelayFrameError, RelayRefusal,
    HEADER, MAX_FRAME,
};
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadHalf};

/// Read exactly one frame and not a byte more.
pub async fn read_frame(stream: &mut (impl AsyncRead + Unpin)) -> io::Result<RelayFrame> {
    let mut header = [0; HEADER];
    stream.read_exact(&mut header).await?;
    let header = parse_header(header).map_err(invalid)?;
    let mut body = [0; MAX_FRAME - HEADER];
    let body = &mut body[..header.body()];
    stream.read_exact(body).await?;
    parse_body(header, body).map_err(invalid)
}

/// [`read_frame`] as a future that owns its half, so a serve loop can keep
/// one read going across its other waits without losing a byte of it.
pub async fn next_frame<S: AsyncRead>(
    mut reader: ReadHalf<S>,
) -> (ReadHalf<S>, io::Result<RelayFrame>) {
    let frame = read_frame(&mut reader).await;
    (reader, frame)
}

/// Write one frame and flush it.
pub async fn write_frame(
    stream: &mut (impl AsyncWrite + Unpin),
    frame: RelayFrame,
) -> io::Result<()> {
    stream.write_all(&frame.encode()).await?;
    stream.flush().await
}

/// What a guest shows an organization's relay before it is joined: its
/// statement, and its signature over the relay's challenge.
pub struct GuestJoin<'a> {
    /// The sealed guest session statement.
    pub credential: Credential,
    /// Signs the relay's challenge with the guest key.
    pub sign: &'a (dyn Fn(&[u8; 32]) -> Option<[u8; 64]> + Sync),
}

/// A reader's side of a relay: ask for `key`, as a guest when `guest` is
/// given, until `Joined`, which leaves the gateway's own bytes next on the
/// stream. `Offline` and `NoAnswer` are `ConnectionRefused` carrying the
/// [`RelayRefusal`].
pub async fn join(
    stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
    key: GatewayKey,
    guest: Option<GuestJoin<'_>>,
) -> io::Result<()> {
    write_frame(stream, RelayFrame::Connect { key }).await?;
    let mut answer = read_frame(stream).await?;
    if let Some(guest) = guest {
        let RelayFrame::Challenge { nonce } = answer else {
            return Err(refused(answer));
        };
        let signature =
            (guest.sign)(&nonce).ok_or_else(|| io::Error::from(io::ErrorKind::Other))?;
        write_frame(
            stream,
            RelayFrame::Credential {
                bytes: guest.credential,
            },
        )
        .await?;
        write_frame(stream, RelayFrame::Proof { signature }).await?;
        answer = read_frame(stream).await?;
    }
    match answer {
        RelayFrame::Joined => Ok(()),
        other => Err(refused(other)),
    }
}

fn refused(frame: RelayFrame) -> io::Error {
    RelayRefusal::of(frame).map_or_else(|| io::ErrorKind::InvalidData.into(), io::Error::from)
}

fn invalid(error: RelayFrameError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}
