use nessa_deployment::{application::Admission, Epoch};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const MAGIC: &[u8; 12] = b"NESSA-RELAY1";
const SERVE: u8 = 1;
const REFUSE: u8 = 0;

pub(super) async fn ask(
    stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
    expected: Epoch,
) -> std::io::Result<Admission> {
    let mut preamble = [0u8; 20];
    preamble[..12].copy_from_slice(MAGIC);
    preamble[12..].copy_from_slice(&expected.get().to_be_bytes());
    stream.write_all(&preamble).await?;
    stream.flush().await?;
    let answer = stream.read_u8().await?;
    Ok(if answer == SERVE {
        Admission::Serve
    } else {
        Admission::Refuse
    })
}

pub(super) async fn expected(
    stream: &mut (impl AsyncRead + Unpin),
) -> std::io::Result<Option<Epoch>> {
    let mut preamble = [0u8; 20];
    stream.read_exact(&mut preamble).await?;
    if &preamble[..12] != MAGIC {
        return Ok(None);
    }
    let mut epoch = [0u8; 8];
    epoch.copy_from_slice(&preamble[12..]);
    Ok(Epoch::new(u64::from_be_bytes(epoch)).ok())
}

pub(super) async fn answer(
    stream: &mut (impl AsyncWrite + Unpin),
    admission: Admission,
) -> std::io::Result<()> {
    let byte = match admission {
        Admission::Serve => SERVE,
        Admission::Refuse => REFUSE,
    };
    stream.write_all(&[byte]).await?;
    stream.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_target_reads_the_epoch_the_relay_expects() {
        let (mut relay, mut target) = tokio::io::duplex(64);
        let epoch = Epoch::new(7).unwrap();
        let asked = tokio::spawn(async move { ask(&mut relay, epoch).await.unwrap() });
        assert_eq!(expected(&mut target).await.unwrap(), Some(epoch));
        answer(&mut target, Admission::Refuse).await.unwrap();
        assert_eq!(asked.await.unwrap(), Admission::Refuse);
    }

    #[tokio::test]
    async fn anything_else_names_no_epoch() {
        let (mut client, mut target) = tokio::io::duplex(64);
        client
            .write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n")
            .await
            .unwrap();
        assert_eq!(expected(&mut target).await.unwrap(), None);
    }
}
