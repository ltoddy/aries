use agent_client_protocol::v1::schema::CancelNotification;

use crate::acp::connection::AgentConnection;
use crate::acp::error::RequestError;

pub fn cancel_prompt(
    connection: &AgentConnection,
    notification: CancelNotification,
) -> Result<(), RequestError> {
    connection.set_cancelled(true);
    connection.client().send_notification(notification).map_err(RequestError::from)
}
