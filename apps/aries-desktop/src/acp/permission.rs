use agent_client_protocol::v1::schema::{PermissionOption, PermissionOptionId};
use tokio::sync::oneshot;

use crate::i18n::session as text;

#[derive(Debug)]
pub struct Permission {
    title: Option<String>,
    options: Vec<PermissionOption>,
    response: oneshot::Sender<Option<PermissionOptionId>>,
}

impl Permission {
    pub fn new(
        title: Option<String>,
        options: Vec<PermissionOption>,
        response: oneshot::Sender<Option<PermissionOptionId>>,
    ) -> Self {
        Self { title, options, response }
    }

    pub fn title(&self) -> &str {
        self.title.as_deref().unwrap_or(text::permission_request())
    }

    pub fn options(&self) -> &[PermissionOption] {
        &self.options
    }

    pub fn respond(self, option: Option<PermissionOptionId>) {
        let option = option.filter(|id| self.options.iter().any(|option| &option.option_id == id));
        let _ = self.response.send(option);
    }
}
