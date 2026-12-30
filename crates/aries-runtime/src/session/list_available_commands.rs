use aries_extension::AvailableCommand;

use crate::session::Session;

pub const COMPACT: &str = "compact";

pub const BUILTIN_COMMANDS: &[(&str, &str)] =
    &[(COMPACT, "[builtin] compress the conversation context")];

impl Session {
    pub fn list_available_commands(&self) -> Vec<AvailableCommand> {
        [Self::list_builtin_commands(), self.extensions.available_commands()].concat()
    }

    fn list_builtin_commands() -> Vec<AvailableCommand> {
        vec![AvailableCommand::new(COMPACT, "[builtin] compress the conversation context", None)]
    }
}
