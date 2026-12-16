use agent_client_protocol::v1::schema::{QuotaStatusRequest, QuotaStatusResponse};
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{Client, Error};

pub async fn quota_status(
    _: QuotaStatusRequest,
    responder: Responder<QuotaStatusResponse>,
    _: ConnectionTo<Client>,
) -> Result<(), Error> {
    responder.respond(QuotaStatusResponse::new(vec![]))
}
