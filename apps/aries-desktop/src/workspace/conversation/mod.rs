mod attachment;
mod composer;
pub mod draft;
mod media;
pub mod model;
pub mod prompt_queue;
mod slash_commands;
pub mod subagent_link;
mod subagent_message;
mod text;
mod thought_message;
pub mod timeline;
mod tool_content;
mod tool_details;
pub mod tool_message;
mod user_message;
use gpui_kit::{App, ClickEvent, Div, ParentElement, Styled, Window, div, relative, rems};

pub use self::composer::{
    Composer, ComposerButtons, ComposerInput, ComposerLayout, PermissionPrompt, SendMode,
};
pub use self::slash_commands::CommandMenuAction;
pub use self::text::single_line;
use crate::workspace::settings::ChatWidth;

const MIN_CHAT_WIDTH_REM: f32 = 36.;

fn chat_column(width: ChatWidth, column: Div) -> Div {
    let (width_fraction, max_width_rem) = match width {
        ChatWidth::Focused => (0.8, 42.),
        ChatWidth::Comfortable => (0.88, 58.),
        ChatWidth::Wide => (1., 88.),
    };
    let max_container_width = rems(max_width_rem / width_fraction);
    div()
        .w_full()
        .min_w_0()
        .max_w(max_container_width)
        .mx_auto()
        .flex()
        .justify_center()
        .child(column.min_w(relative(width_fraction)).flex_basis(rems(MIN_CHAT_WIDTH_REM)))
}

pub type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
