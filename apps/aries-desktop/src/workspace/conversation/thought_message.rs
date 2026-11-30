use gpui_kit::assets::IconName;
use gpui_kit::base::motion::{Presence, Transition};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::workspace::SessionView;
use crate::workspace::conversation::ClickHandler;
use crate::workspace::conversation::model::Message;
use crate::workspace::conversation::text::{DisclosureChevron, code_block_actions, link_handler};
use crate::workspace::settings::palette::Palette;
use crate::workspace::settings::typography;

#[derive(IntoElement)]
pub struct ThoughtMessage {
    index: usize,
    id: ElementId,
    expanded: bool,
    content: ThoughtContent,
    palette: Palette,
    on_toggle: ClickHandler,
    session: Option<WeakEntity<SessionView>>,
}

impl ThoughtMessage {
    pub fn from_message(
        index: usize,
        p: Palette,
        message: &Message,
        id: ElementId,
        expanded: bool,
        markdown: Option<Entity<TextViewState>>,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let title = message.title().to_owned();
        let text = message.text().to_owned();
        ThoughtMessage::new(
            index,
            id,
            expanded,
            ThoughtContent::new(title, text, markdown),
            p,
            on_toggle,
        )
    }

    fn new(
        index: usize,
        id: ElementId,
        expanded: bool,
        content: ThoughtContent,
        palette: Palette,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            index,
            id,
            expanded,
            content,
            palette,
            on_toggle: Box::new(on_toggle),
            session: None,
        }
    }

    pub fn with_session(mut self, session: WeakEntity<SessionView>) -> Self {
        self.session = Some(session);
        self
    }
}

struct ThoughtContent {
    title: String,
    text: String,
    markdown: Option<Entity<TextViewState>>,
}

impl ThoughtContent {
    fn new(title: String, text: String, markdown: Option<Entity<TextViewState>>) -> Self {
        Self { title, text, markdown }
    }
}

impl RenderOnce for ThoughtMessage {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { index, id, expanded, content, palette: p, on_toggle, session } = self;
        let ThoughtContent { title, text, markdown } = content;
        div()
            .id(("message", index))
            .aria_label(title.clone())
            .aria_value(text)
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                Button::new(("toggle-thought", index))
                    .ghost()
                    .xsmall()
                    .w_full()
                    .h_6()
                    .px_0()
                    .text_color(p.muted())
                    .accessibility_label(if expanded {
                        "收起思考过程"
                    } else {
                        "展开思考过程"
                    })
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .text_left()
                            .child(DisclosureChevron::new(id.clone(), expanded))
                            .child(Icon::new(IconName::Brain).size(rems(0.875)).flex_shrink_0())
                            .child(title),
                    )
                    .on_click(on_toggle),
            )
            .when_some(markdown, |body, markdown| {
                body.child(ThoughtBody::new(
                    id.clone(),
                    div()
                        .w_full()
                        .min_w_0()
                        .child(
                            TextView::new(&markdown)
                                .map(typography::style_markdown)
                                .selectable(true)
                                .scrollable(false)
                                .when_some(session, |view, session| {
                                    view.on_link_click(link_handler(session))
                                })
                                .w_full()
                                .code_block_actions(move |code_block, _window, cx| {
                                    code_block_actions(
                                        id.clone(),
                                        code_block,
                                        cx.theme().muted_foreground,
                                    )
                                })
                                .text_color(p.muted()),
                        )
                        .into_any_element(),
                ))
            })
            .into_any_element()
    }
}

#[derive(IntoElement)]
struct ThoughtBody {
    id: ElementId,
    child: AnyElement,
}

impl ThoughtBody {
    fn new(id: ElementId, child: AnyElement) -> Self {
        Self { id, child }
    }
}

impl RenderOnce for ThoughtBody {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let motion = cx.theme().motion_tokens();
        let presence = Presence::new((self.id, "body"), true)
            .transition(Transition::new(motion.duration_fast).easing(motion.easing_enter.clone()))
            .sample(window, cx);
        div().w_full().min_w_0().opacity(presence.progress).child(self.child)
    }
}
