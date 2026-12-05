use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::conversation as text;
use crate::workspace::conversation::attachment::{
    attachment_card, attachment_name, attachment_subtitle, thumbnail,
};
use crate::workspace::conversation::composer::Composer;
use crate::workspace::settings::palette::Palette;

impl Composer {
    pub fn render_attachments<Preview, Remove>(
        &self,
        p: Palette,
        cx: &App,
        preview: impl Fn(u64) -> Preview,
        remove: impl Fn(u64) -> Remove,
    ) -> Option<AnyElement>
    where
        Preview: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        Remove: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        if self.attachments.is_empty() && !self.is_loading() {
            return None;
        }
        Some(
            div()
                .id("draft-attachments")
                .flex()
                .flex_wrap()
                .gap_2()
                .children(self.attachments.iter().map(|attachment| {
                    let id = attachment.id();
                    let name = SharedString::from(attachment.display_name());
                    let icon = if attachment.mime_type().starts_with("image/") {
                        IconName::Image
                    } else if attachment.mime_type().starts_with("audio/") {
                        IconName::FileMusic
                    } else {
                        IconName::FileText
                    };
                    let image = attachment.image();
                    let has_image = image.is_some();
                    let leading = match image {
                        Some(image) => Button::new(("attachment-thumbnail", id))
                            .ghost()
                            .size_12()
                            .p_1()
                            .flex_shrink_0()
                            .accessibility_label(text::preview_image(&name))
                            .child(thumbnail(image, cx, move || Icon::new(icon).into_any_element()))
                            .on_click(preview(id))
                            .into_any_element(),
                        None => Icon::new(icon).size_6().into_any_element(),
                    };
                    let remove_button = Button::new(("remove-attachment", id))
                        .ghost()
                        .small()
                        .icon(IconName::X)
                        .accessibility_label(text::remove_attachment(&name))
                        .on_click(remove(id));
                    attachment_card(
                        ("draft-attachment", id),
                        leading,
                        attachment_name(name.clone()).id(("attachment-name", id)).tooltip(
                            move |window, cx| Tooltip::new(name.clone()).build(window, cx),
                        ),
                        attachment_subtitle(p)
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(format!("{:.1} KiB", attachment.size() as f64 / 1024.))
                            .when(has_image, |row| {
                                row.child(
                                    Button::new(("preview-attachment", id))
                                        .ghost()
                                        .xsmall()
                                        .label(text::preview())
                                        .on_click(preview(id)),
                                )
                            }),
                        p,
                        cx,
                    )
                    .p_2()
                    .w_64()
                    .flex_shrink_0()
                    .child(remove_button)
                }))
                .when(self.is_loading(), |row| {
                    row.child(
                        div().text_sm().text_color(p.muted()).child(text::adding_attachments()),
                    )
                })
                .into_any_element(),
        )
    }
}
