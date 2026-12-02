use std::io;

use aries_proto::{GetSessionSystemPromptRequest, GetSessionSystemPromptResponse};
use tonic::{Request, Response, Status};

use crate::service::AriesServiceImpl;

impl AriesServiceImpl {
    pub async fn __get_session_system_prompt(
        &self,
        request: Request<GetSessionSystemPromptRequest>,
    ) -> Result<Response<GetSessionSystemPromptResponse>, Status> {
        let request = request.into_inner();
        let session_id = request.session_id;

        let session_dir = self.gctx.session_root_dir().join(format!("session-{session_id}"));
        let file_path = session_dir.join("system-prompt.md");

        let system_prompt = tokio::fs::read_to_string(&file_path).await.map_err(|err| {
            let file_path = file_path.display();
            if err.kind() == io::ErrorKind::NotFound {
                Status::not_found(format!(
                    "system prompt not found for session {session_id}: {file_path}"
                ))
            } else {
                Status::internal(format!("failed to read system prompt {file_path}: {err}",))
            }
        })?;

        let resp = GetSessionSystemPromptResponse { system_prompt };
        Ok(Response::new(resp))
    }
}
