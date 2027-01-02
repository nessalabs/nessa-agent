use crate::PostgresError;
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider},
    pki_types::{pem::PemObject, CertificateDer, ServerName, UnixTime},
    ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
};
use sha2::{Digest, Sha256, Sha384, Sha512};
use std::{
    future::Future,
    io,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_postgres::tls::{ChannelBinding, MakeTlsConnect, TlsConnect, TlsStream};
use tokio_rustls::TlsConnector;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TlsMode {
    #[default]
    Prefer,
    Require,
    Disable,
}

#[derive(Debug)]
struct NoCertificateVerification(Arc<CryptoProvider>);

impl ServerCertVerifier for NoCertificateVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

#[derive(Clone)]
pub(super) struct MakeRustlsConnect {
    config: Arc<ClientConfig>,
    #[cfg(test)]
    verifies_cert: bool,
}

impl MakeRustlsConnect {
    pub(super) fn new(
        root_ca_pem: Option<&[u8]>,
        verify_certs: bool,
    ) -> Result<Self, PostgresError> {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let builder = ClientConfig::builder_with_provider(Arc::clone(&provider))
            .with_safe_default_protocol_versions()
            .map_err(|error| {
                PostgresError::Invalid(format!("invalid TLS protocol config: {error}"))
            })?;
        let config = if verify_certs {
            let mut roots = RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            if let Some(pem) = root_ca_pem {
                let mut added = 0usize;
                for parsed in CertificateDer::pem_slice_iter(pem) {
                    let cert = parsed.map_err(|error| {
                        PostgresError::Invalid(format!("invalid postgres root CA PEM: {error}"))
                    })?;
                    roots.add(cert).map_err(|error| {
                        PostgresError::Invalid(format!(
                            "unusable postgres root CA certificate: {error}"
                        ))
                    })?;
                    added += 1;
                }
                if added == 0 {
                    return Err(PostgresError::Invalid(
                        "postgres root CA PEM contained no certificates".into(),
                    ));
                }
            }
            builder.with_root_certificates(roots).with_no_client_auth()
        } else {
            builder
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(NoCertificateVerification(provider)))
                .with_no_client_auth()
        };
        Ok(Self {
            config: Arc::new(config),
            #[cfg(test)]
            verifies_cert: verify_certs,
        })
    }

    #[cfg(test)]
    pub(super) fn verifies_cert(&self) -> bool {
        self.verifies_cert
    }
}

impl<S> MakeTlsConnect<S> for MakeRustlsConnect
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    type Stream = RustlsStream<S>;
    type TlsConnect = RustlsConnect;
    type Error = io::Error;

    fn make_tls_connect(&mut self, hostname: &str) -> Result<Self::TlsConnect, Self::Error> {
        let domain = ServerName::try_from(hostname.to_owned()).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid postgres TLS hostname '{hostname}': {error}"),
            )
        })?;
        Ok(RustlsConnect {
            connector: TlsConnector::from(Arc::clone(&self.config)),
            domain,
        })
    }
}

pub(super) struct RustlsConnect {
    connector: TlsConnector,
    domain: ServerName<'static>,
}

impl<S> TlsConnect<S> for RustlsConnect
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    type Stream = RustlsStream<S>;
    type Error = io::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Stream, Self::Error>> + Send>>;

    fn connect(self, stream: S) -> Self::Future {
        Box::pin(async move {
            let tls = self.connector.connect(self.domain, stream).await?;
            Ok(RustlsStream(tls))
        })
    }
}

pub(super) struct RustlsStream<S>(tokio_rustls::client::TlsStream<S>);

impl<S> AsyncRead for RustlsStream<S>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_read(cx, buf)
    }
}

impl<S> AsyncWrite for RustlsStream<S>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

enum ChannelHash {
    Sha256,
    Sha384,
    Sha512,
}

fn read_der_tlv(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&len_byte, rest) = rest.split_first()?;
    let (len, rest) = if len_byte < 0x80 {
        (usize::from(len_byte), rest)
    } else {
        let count = usize::from(len_byte & 0x7f);
        if count == 0 || count > std::mem::size_of::<usize>() || rest.len() < count {
            return None;
        }
        let mut len = 0usize;
        for &b in &rest[..count] {
            len = (len << 8) | usize::from(b);
        }
        (len, &rest[count..])
    };
    if rest.len() < len {
        return None;
    }
    Some((tag, &rest[..len], &rest[len..]))
}

fn pss_hash_algorithm(params: &[u8]) -> Option<ChannelHash> {
    const OID_SHA1: &[u8] = &[0x2b, 0x0e, 0x03, 0x02, 0x1a];
    const OID_SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
    const OID_SHA384: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x02];
    const OID_SHA512: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03];

    if params.is_empty() {
        return Some(ChannelHash::Sha256);
    }
    let (tag, seq, _) = read_der_tlv(params)?;
    if tag != 0x30 {
        return None;
    }
    if seq.is_empty() {
        return Some(ChannelHash::Sha256);
    }
    let (field_tag, field_val, _) = read_der_tlv(seq)?;
    if field_tag != 0xa0 {
        return Some(ChannelHash::Sha256);
    }
    let (alg_tag, alg_seq, _) = read_der_tlv(field_val)?;
    if alg_tag != 0x30 {
        return None;
    }
    let (oid_tag, oid, _) = read_der_tlv(alg_seq)?;
    if oid_tag != 0x06 {
        return None;
    }
    match oid {
        OID_SHA1 | OID_SHA256 => Some(ChannelHash::Sha256),
        OID_SHA384 => Some(ChannelHash::Sha384),
        OID_SHA512 => Some(ChannelHash::Sha512),
        _ => None,
    }
}

fn cert_channel_hash(cert_der: &[u8]) -> Option<ChannelHash> {
    const MD5_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x04];
    const SHA1_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x05];
    const RSASSA_PSS: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0a];
    const SHA256_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b];
    const SHA384_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0c];
    const SHA512_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0d];
    const SHA1_ECDSA: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x01];
    const SHA256_ECDSA: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02];
    const SHA384_ECDSA: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x03];
    const SHA512_ECDSA: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x04];
    const SHA1_DSA: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x38, 0x04, 0x03];
    const SHA256_DSA: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x02];

    let (cert_tag, cert_body, _) = read_der_tlv(cert_der)?;
    if cert_tag != 0x30 {
        return None;
    }
    let (tbs_tag, _, rest) = read_der_tlv(cert_body)?;
    if tbs_tag != 0x30 {
        return None;
    }
    let (sig_alg_tag, sig_alg_body, _) = read_der_tlv(rest)?;
    if sig_alg_tag != 0x30 {
        return None;
    }
    let (oid_tag, oid, params) = read_der_tlv(sig_alg_body)?;
    if oid_tag != 0x06 {
        return None;
    }
    match oid {
        MD5_RSA | SHA1_RSA | SHA1_ECDSA | SHA1_DSA | SHA256_RSA | SHA256_ECDSA | SHA256_DSA => {
            Some(ChannelHash::Sha256)
        }
        SHA384_RSA | SHA384_ECDSA => Some(ChannelHash::Sha384),
        SHA512_RSA | SHA512_ECDSA => Some(ChannelHash::Sha512),
        RSASSA_PSS => pss_hash_algorithm(params),
        _ => None,
    }
}

pub(super) fn tls_server_end_point_bytes(cert_der: &[u8]) -> Option<Vec<u8>> {
    match cert_channel_hash(cert_der) {
        Some(ChannelHash::Sha256) => Some(Sha256::digest(cert_der).to_vec()),
        Some(ChannelHash::Sha384) => Some(Sha384::digest(cert_der).to_vec()),
        Some(ChannelHash::Sha512) => Some(Sha512::digest(cert_der).to_vec()),
        None => None,
    }
}

pub(super) fn tls_server_end_point(cert_der: &[u8]) -> ChannelBinding {
    match tls_server_end_point_bytes(cert_der) {
        Some(digest) => ChannelBinding::tls_server_end_point(digest),
        None => ChannelBinding::none(),
    }
}

impl<S> TlsStream for RustlsStream<S>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    fn channel_binding(&self) -> ChannelBinding {
        let Some(cert) = self
            .0
            .get_ref()
            .1
            .peer_certificates()
            .and_then(|c| c.first())
        else {
            return ChannelBinding::none();
        };
        tls_server_end_point(cert.as_ref())
    }
}
