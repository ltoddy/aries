mod attachment;
mod composer;
pub mod draft;
mod media;
pub mod model;
pub mod prompt_queue;
mod slash_commands;
mod subagent_message;
mod text;
mod thought_message;
pub mod timeline;
mod tool_content;
mod tool_details;
pub mod tool_message;
mod user_message;
use gpui_kit::{App, ClickEvent, Window};

pub use self::composer::{
    Composer, ComposerButtons, ComposerInput, ComposerLayout, PermissionPrompt, SendMode,
};
pub use self::slash_commands::CommandMenuAction;
pub use self::text::single_line;

pub type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
