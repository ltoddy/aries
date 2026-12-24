use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use futures::Stream;
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use tonic::transport::server::Connected;
use tonic::transport::{Channel, Endpoint, Uri};

use crate::error::ConnectError;

pub struct PipeConnection {
    inner: NamedPipeServer,
}

impl PipeConnection {
    fn new(inner: NamedPipeServer) -> Self {
        Self { inner }
    }
}

impl Connected for PipeConnection {
    type ConnectInfo = ();

    fn connect_info(&self) -> Self::ConnectInfo {}
}

impl AsyncRead for PipeConnection {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for PipeConnection {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

pub struct Socket {
    endpoint: String,
    _lock: File,
}

impl Socket {
    fn new(endpoint: String, lock: File) -> Self {
        Self { endpoint, _lock: lock }
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }
}

fn fnv1a_128(bytes: impl AsRef<[u8]>) -> u128 {
    let bytes = bytes.as_ref();
    let mut hash = 0x6c62272e07bb014262b821756295c58d_u128;
    for byte in bytes {
        hash ^= u128::from(*byte);
        hash = hash.wrapping_mul(0x0000000001000000000000000000013b_u128);
    }
    hash
}

pub fn endpoint_label(root_dir: impl AsRef<Path>) -> String {
    let root_dir = root_dir.as_ref();
    let canonical = fs::canonicalize(root_dir).unwrap_or_else(|_| root_dir.to_path_buf());
    let normalized = canonical.to_string_lossy().to_ascii_lowercase();
    let hash = fnv1a_128(normalized.as_bytes());
    format!(r"\\.\pipe\aries-{hash:032x}")
}

pub async fn bind(
    root_dir: impl AsRef<Path>,
) -> io::Result<(Socket, impl Stream<Item = io::Result<PipeConnection>> + 'static)> {
    let root_dir = root_dir.as_ref();
    fs::create_dir_all(root_dir)?;

    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root_dir.join("aries.lock"))?;

    lock.try_lock().map_err(|err| match err {
        TryLockError::WouldBlock => {
            io::Error::new(io::ErrorKind::AddrInUse, "another Aries IPC server is running")
        },
        TryLockError::Error(source) => source,
    })?;

    let pipe_name = endpoint_label(root_dir);
    let initial = ServerOptions::new()
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .create(&pipe_name)?;
    let socket = Socket::new(pipe_name.clone(), lock);
    let incoming =
        futures::stream::try_unfold((pipe_name, initial), |(pipe_name, server)| async move {
            server.connect().await?;
            let next = ServerOptions::new().reject_remote_clients(true).create(&pipe_name)?;
            Ok::<_, io::Error>(Some((PipeConnection::new(server), (pipe_name, next))))
        });
    Ok((socket, incoming))
}

pub struct Connector {
    pipe_name: String,
    endpoint: Endpoint,
}

impl Connector {
    fn new(pipe_name: String, endpoint: Endpoint) -> Self {
        Self { pipe_name, endpoint }
    }

    pub fn prepare(root_dir: impl AsRef<Path>, timeout: Duration) -> Result<Self, ConnectError> {
        let root_dir = root_dir.as_ref();
        let pipe_name = endpoint_label(root_dir);
        let endpoint = Endpoint::from_static("http://tonic").connect_timeout(timeout);
        Ok(Self::new(pipe_name, endpoint))
    }

    pub async fn connect(&self) -> Result<Channel, tonic::transport::Error> {
        let pipe_name = self.pipe_name.clone();
        self.endpoint
            .connect_with_connector(tower::service_fn(move |_: Uri| {
                let pipe_name = pipe_name.clone();
                async move {
                    let client = ClientOptions::new().open(&pipe_name)?;
                    Ok::<_, io::Error>(TokioIo::new(client))
                }
            }))
            .await
    }
}
