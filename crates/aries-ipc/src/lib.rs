mod error;
mod scheduler;
mod service;
mod socket;

use std::future::Future;

use aries_init::GlobalContext;
use aries_proto::aries_service_server::AriesServiceServer;
use tokio_stream::wrappers::UnixListenerStream;
use tonic::transport::Server;

pub use crate::error::ServeError;
pub use crate::service::AriesServiceImpl;

pub async fn serve(
    gctx: GlobalContext,
    shutdown: impl Future<Output = ()>,
) -> Result<(), ServeError> {
    let (_socket, listener) =
        socket::Socket::bind(gctx.root_dir()).await.map_err(ServeError::bind)?;
    let db = aries_persistence::connect(gctx.root_dir()).await.map_err(ServeError::database)?;
    let _scheduler =
        scheduler::Scheduler::start(db.clone()).await.map_err(ServeError::scheduler)?;
    tracing::info!(path = %gctx.root_dir().join("aries.sock").display(), "Aries IPC server listening");

    Server::builder()
        .add_service(AriesServiceServer::new(AriesServiceImpl::new(gctx, db)))
        .serve_with_incoming_shutdown(UnixListenerStream::new(listener), shutdown)
        .await
        .map_err(ServeError::transport)?;
    tracing::info!("Aries IPC server stopped");
    Ok(())
}
