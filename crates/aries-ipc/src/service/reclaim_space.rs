use std::io;
use std::path::Path;

use aries_proto::{ReclaimSpaceRequest, ReclaimSpaceResponse};
use futures::StreamExt;
use tokio::fs;
use tonic::{Request, Response, Status};

use crate::service::AriesServiceImpl;

impl AriesServiceImpl {
    pub async fn __reclaim_space(
        &self,
        request: Request<ReclaimSpaceRequest>,
    ) -> Result<Response<ReclaimSpaceResponse>, Status> {
        let request = request.into_inner();

        let mut repository = self.session_repo.clone();
        let sessions = repository
            .find()
            .await
            .map_err(|err| Status::internal(format!("failed to find sessions: {:?}", err)))?;

        let session_ids = sessions.into_iter().map(|s| s.session_id).collect::<Vec<_>>();
        let session_root_dir = self.gctx.session_root_dir();
        let bytes = futures::stream::iter(session_ids)
            .map(|session_id| {
                let dir = session_root_dir.join(format!("session-{session_id}")).join("logs");

                async move {
                    let Ok(size) = dir_size(&dir).await else { return 0 };

                    if request.dry_run {
                        return size;
                    }
                    if fs::remove_dir_all(&dir).await.is_ok() { size } else { 0 }
                }
            })
            .buffer_unordered(4)
            .fold(0_u64, |total, size| async move { total + size })
            .await;

        let resp = ReclaimSpaceResponse { bytes };
        Ok(Response::new(resp))
    }
}

async fn dir_size(root: impl AsRef<Path>) -> io::Result<u64> {
    let root = root.as_ref();

    if !fs::symlink_metadata(root).await?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }

    let mut bytes = 0;
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let mut entries = fs::read_dir(dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let metadata = entry.metadata().await?;
            if metadata.is_dir() {
                dirs.push(entry.path());
            } else if metadata.is_file() {
                bytes += metadata.len();
            }
        }
    }
    Ok(bytes)
}
