//! RFC 8484 POST, with a fixed bootstrap address and WebPKI hostname
//! verification. No ambient proxy, redirect, cookie or OS resolver.
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    Request, Uri,
    body::Bytes,
    client::conn::{http1, http2},
};
use hyper_util::rt::{TokioExecutor, TokioIo};
use std::{
    io,
    net::SocketAddr,
    sync::{Arc, LazyLock},
};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::Mutex;
use tokio_rustls::{
    TlsConnector,
    rustls::{self, pki_types::ServerName},
};

/// Bidirectional byte stream supplied by the tunnel or a direct socket.
pub trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}
/// Owned stream used for one TLS connection.
pub type Connection = Box<dyn Stream>;
/// The unencoded DNS message submitted in a POST.
type Body = Full<Bytes>;
/// Cloneable handle for multiplexed HTTP/2 requests.
type Sender = http2::SendRequest<Body>;

/// Validated endpoint with a session-local connection pool.
pub(super) struct Server {
    /// Public display name, never the configured URL.
    pub label: &'static str,
    /// Whether the dial must use the selected proxy.
    pub proxy: bool,
    /// Bootstrap address including the configured HTTPS port.
    addr: SocketAddr,
    /// Certificate identity taken from the URL.
    name: ServerName<'static>,
    /// Full request URI, which may include private identifiers.
    uri: Uri,
    /// Only HTTP/2 senders are shared between concurrent requests.
    session: Mutex<Option<Sender>>,
}
/// Common trust roots and ALPN settings. Failure disables HTTPS requests.
static TLS: LazyLock<Result<TlsConnector, rustls::Error>> = LazyLock::new(|| {
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let mut config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_root_certificates(roots)
    .with_no_client_auth();
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(TlsConnector::from(Arc::new(config)))
});

impl Server {
    /// Reject non-HTTPS, implicit name lookups and the intercepted DNS port.
    pub(super) fn new(label: &'static str, url: &str, ip: &str, proxy: bool) -> Option<Self> {
        let url = url::Url::parse(url.trim()).ok()?;
        if url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || url.as_str().len() > 2048
        {
            return None;
        }
        let host = url.host_str()?;
        let ip = if ip.trim().is_empty() {
            host
        } else {
            ip.trim()
        }
        .parse::<std::net::Ipv4Addr>()
        .ok()?;
        if ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast() {
            return None;
        }
        let addr = SocketAddr::new(ip.into(), url.port_or_known_default()?);
        if addr.port() == 0 || addr.port() == 53 {
            return None;
        }
        Some(Self {
            label,
            proxy,
            addr,
            name: ServerName::try_from(host.to_owned()).ok()?,
            uri: url.as_str().parse().ok()?,
            session: Mutex::new(None),
        })
    }

    /// Return a bounded DNS response with the age of the HTTP cache deducted.
    pub(super) async fn post(&self, q: &[u8], dial: &super::Dial) -> io::Result<Vec<u8>> {
        let mut request = Request::post(self.uri.clone())
            .header("content-type", "application/dns-message")
            .header("accept", "application/dns-message")
            .header("cache-control", "no-store")
            .body(Full::new(Bytes::copy_from_slice(q)))
            .map_err(io::Error::other)?;
        let mut session = self.session.lock().await;
        if session.as_ref().is_some_and(|s| s.is_closed()) {
            *session = None;
        }
        let mut single = None;
        if session.is_none() {
            let stream = dial(self.addr, self.proxy).await?;
            let connector = TLS.as_ref().map_err(|_| super::failed())?;
            let tls = connector.connect(self.name.clone(), stream).await?;
            let h2 = tls.get_ref().1.alpn_protocol() == Some(b"h2");
            if h2 {
                let (tx, conn) = http2::handshake(TokioExecutor::new(), TokioIo::new(tls))
                    .await
                    .map_err(io::Error::other)?;
                tokio::spawn(async move {
                    let _ = conn.await;
                });
                *session = Some(tx);
            } else {
                let (tx, conn) = http1::handshake(TokioIo::new(tls))
                    .await
                    .map_err(io::Error::other)?;
                tokio::spawn(async move {
                    let _ = conn.await;
                });
                single = Some(tx);
            }
        }
        let shared = session.clone();
        drop(session);
        let response = if let Some(mut tx) = shared {
            tx.ready().await.map_err(io::Error::other)?;
            tx.send_request(request).await
        } else if let Some(mut tx) = single {
            let host = self.uri.authority().ok_or_else(super::failed)?.as_str();
            request
                .headers_mut()
                .insert("host", host.parse().map_err(io::Error::other)?);
            *request.uri_mut() = self
                .uri
                .path_and_query()
                .ok_or_else(super::failed)?
                .as_str()
                .parse()
                .map_err(io::Error::other)?;
            tx.send_request(request).await
        } else {
            return Err(super::failed());
        }
        .map_err(io::Error::other)?;
        let headers = response.headers();
        let mime = headers
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
            .unwrap_or("");
        if response.status() != 200 || !mime.trim().eq_ignore_ascii_case("application/dns-message")
        {
            return Err(super::failed());
        }
        let age = headers
            .get("age")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0);
        let mut bytes = Limited::new(response.into_body(), 65535)
            .collect()
            .await
            .map_err(|_| super::failed())?
            .to_bytes()
            .to_vec();
        if age > 0 {
            let parsed = super::wire::parse(q, &bytes).ok_or_else(super::failed)?;
            super::age(&mut bytes, &parsed.ttls, age);
        }
        Ok(bytes)
    }
}
