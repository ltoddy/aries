use agent_client_protocol::v1::schema::{RewindSessionRequest, RewindSessionResponse};
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{Client, Error};

pub async fn rewind_session(
    req: RewindSessionRequest,
    responder: Responder<RewindSessionResponse>,
    _: ConnectionTo<Client>,
) -> Result<(), Error> {
    responder.respond_with_error(
        Error::invalid_params().data(format!("Cursor {} does not support rewind", req.cursor_id)),
    )
}
