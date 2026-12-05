use gpui_kit::base::SelectableText;
use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::copy::copy_button;
use crate::i18n::conversation as text;
use crate::workspace::conversation::attachment::Attachment;
use crate::workspace::conversation::media::MessageImages;
use crate::workspace::conversation::model::Message;
use crate::workspace::settings::palette::Palette;
use crate::workspace::settings::typography;
use crate::workspace::{SessionView, UserAvatar};

#[derive(IntoElement)]
pub struct UserMessage {
    index: usize,
    text: SharedString,
    attachments: Vec<AnyElement>,
    palette: Palette,
}

impl UserMessage {
    pub fn from_message(
        index: usize,
        message: &Message,
        images: &MessageImages,
        p: Palette,
        session: WeakEntity<SessionView>,
    ) -> Self {
        let text = SharedString::from(message.text());
        let attachments = message
            .attachments()
            .map(|(attachment_index, content)| {
                Attachment::from_content(
                    index,
                    attachment_index,
                    content,
                    images.attachment(index, attachment_index),
                    p,
                )
                .with_session(session.clone())
                .into_any_element()
            })
            .collect();
        UserMessage::new(index, text, attachments, p)
    }

    fn new(
        index: usize,
        text: SharedString,
        attachments: Vec<AnyElement>,
        palette: Palette,
    ) -> Self {
        Self { index, text, attachments, palette }
    }
}

impl RenderOnce for UserMessage {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { index, text, attachments, palette: p } = self;
        div()
            .id(("message", index))
            .aria_label(text::user_message())
            .aria_value(text.clone())
            .group("user-message")
            .w_full()
            .flex()
            .items_start()
            .justify_end()
            .gap_1()
            .when(!text.is_empty(), |row| {
                row.child(
                    div()
                        .h_6()
                        .self_end()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .opacity(0.45)
                        .group_hover("user-message", |this| this.opacity(1.))
                        .child(copy_button(
                            ("copy-message", index),
                            text.clone(),
                            text::copy_user_message(),
                        )),
                )
            })
            .child(
                div()
                    .min_w_0()
                    .max_w(relative(0.8))
                    .px_3()
                    .py_1()
                    .rounded(cx.theme().radius_lg)
                    .bg(p.bubble())
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(attachments)
                    .when(!text.is_empty(), |bubble| {
                        bubble.child(
                            div()
                                .whitespace_normal()
                                .text_size(typography::body_size())
                                .line_height(rems(1.5))
                                .child(SelectableText::new(("user-message-text", index), text)),
                        )
                    }),
            )
            .when_some(cx.try_global::<UserAvatar>(), |row, avatar| row.child(avatar.element()))
            .into_any_element()
    }
}
