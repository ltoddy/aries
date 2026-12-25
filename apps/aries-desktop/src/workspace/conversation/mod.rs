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
use gpui_kit::{App, ClickEvent, Div, Styled, Window, div, rems};

pub use self::composer::{
    Composer, ComposerButtons, ComposerInput, ComposerLayout, PermissionPrompt, SendMode,
};
pub use self::slash_commands::CommandMenuAction;
pub use self::text::single_line;
use crate::workspace::settings::ChatWidth;
use crate::workspace::settings::typography::BASE_FONT_SIZE;

const FOCUSED_CHAT_WIDTH: f32 = 440.;
const COMFORTABLE_CHAT_WIDTH: f32 = 696.;
const WIDE_CHAT_WIDTH: f32 = 952.;

fn chat_column(width: ChatWidth) -> Div {
    let max_width = match width {
        ChatWidth::Focused => FOCUSED_CHAT_WIDTH,
        ChatWidth::Comfortable => COMFORTABLE_CHAT_WIDTH,
        ChatWidth::Wide => WIDE_CHAT_WIDTH,
    };
    div().w_full().min_w_0().max_w(rems(max_width / BASE_FONT_SIZE)).mx_auto()
}

pub type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
