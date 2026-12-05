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
use gpui_kit::{App, ClickEvent, Div, Styled, Window, div, relative, rems};

pub use self::composer::{
    Composer, ComposerButtons, ComposerInput, ComposerLayout, PermissionPrompt, SendMode,
};
pub use self::slash_commands::CommandMenuAction;
pub use self::text::single_line;
use crate::workspace::settings::ChatWidth;

fn chat_column(width: ChatWidth) -> Div {
    let column = div().w_full().min_w_0().mx_auto();
    match width {
        ChatWidth::Comfortable => column.max_w(rems(46.)),
        ChatWidth::Wide => column.w(relative(0.6)),
        ChatWidth::Full => column,
    }
}

pub type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
