mod error;
mod scheduler;
mod service;
mod socket;

use std::future::Future;

use aries_init::GlobalContext;
use aries_proto::aries_service_server::AriesServiceServer;
use tonic::transport::Server;

pub use crate::error::{ConnectError, ServeError};
pub use crate::scheduler::SchedulerError;
pub use crate::service::AriesServiceImpl;
pub use crate::socket::{Connector, endpoint_label};

pub async fn serve(
    gctx: GlobalContext,
    shutdown: impl Future<Output = ()>,
) -> Result<(), ServeError> {
    let (socket, incoming) = socket::bind(gctx.root_dir()).await.map_err(ServeError::bind)?;
    let db = aries_persistence::connect(gctx.root_dir()).await.map_err(ServeError::database)?;
    let _scheduler = scheduler::Scheduler::start(db.clone()).map_err(ServeError::scheduler)?;
    tracing::info!(endpoint = %socket.endpoint(), "Aries IPC server listening");

    Server::builder()
        .add_service(AriesServiceServer::new(AriesServiceImpl::new(gctx, db)))
        .serve_with_incoming_shutdown(incoming, shutdown)
        .await
        .map_err(ServeError::transport)?;
    tracing::info!("Aries IPC server stopped");
    Ok(())
}
