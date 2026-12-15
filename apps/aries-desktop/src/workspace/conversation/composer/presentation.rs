use gpui_kit::assets::IconName;
use gpui_kit::base::motion::{Presence, Transition};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, Size};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::i18n::conversation as text;
use crate::workspace::conversation::{ClickHandler, chat_column};
use crate::workspace::settings::palette::Palette;
use crate::workspace::settings::{ChatWidth, SendKey, typography};

pub struct ComposerLayout {
    input: Div,
    auxiliary: Vec<AnyElement>,
    plan: Option<AnyElement>,
    config: Option<AnyElement>,
}

impl ComposerLayout {
    pub fn new(input: Div, auxiliary: Vec<AnyElement>) -> Self {
        Self { input, auxiliary, plan: None, config: None }
    }

    pub fn with_plan(mut self, plan: Option<AnyElement>) -> Self {
        self.plan = plan;
        self
    }

    pub fn with_config(mut self, config: Option<AnyElement>) -> Self {
        self.config = config;
        self
    }

    pub fn render(
        self,
        mode: SendMode,
        send_key: SendKey,
        width: ChatWidth,
        p: Palette,
        window: &Window,
    ) -> Div {
        let rem = window.rem_size();
        let input_height =
            rem * (6. * 1.25 + 1. + 0.25 + 2. * 1.5 + 0.5) + Size::Medium.input_py() * 2. + px(2.);
        let remaining_height =
            (window.viewport_size().height - rem * (2.25 + 0.375 + 1.25 + 1.) - input_height)
                .max(Pixels::ZERO);
        let footer_height = (rem * 3.).min(remaining_height * 0.4);
        let auxiliary_height = remaining_height - footer_height;
        div().flex_shrink_0().min_w_0().px_8().pt_1().pb_2().child(
            chat_column(width)
                .flex()
                .flex_col()
                .gap_1()
                .children(self.plan)
                .child(
                    div()
                        .id("composer-auxiliary")
                        .min_h_0()
                        .max_h(auxiliary_height)
                        .overflow_y_scrollbar()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(self.auxiliary),
                )
                .child(self.input)
                .child(
                    div()
                        .id("composer-footer")
                        .min_h_0()
                        .max_h(footer_height)
                        .overflow_y_scrollbar()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap_2()
                        .min_w_0()
                        .child(div().flex_1().min_w_0().children(self.config))
                        .child(
                            div()
                                .min_w_0()
                                .ml_auto()
                                .text_xs()
                                .text_color(p.muted())
                                .whitespace_normal()
                                .text_right()
                                .child(text::composer_shortcuts(
                                    send_key.send_label(),
                                    mode.label(),
                                    send_key.newline_label(),
                                )),
                        ),
                ),
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub enum SendMode {
    Send,
    Enqueue,
    ResumeQueue,
}

impl SendMode {
    pub fn new(busy: bool, has_queue: bool) -> Self {
        if busy {
            Self::Enqueue
        } else if has_queue {
            Self::ResumeQueue
        } else {
            Self::Send
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Send => text::send(),
            Self::Enqueue => text::enqueue(),
            Self::ResumeQueue => text::resume_queue(),
        }
    }

    fn accessibility_label(self) -> &'static str {
        match self {
            Self::Send => text::send_message(),
            Self::Enqueue => text::enqueue_message(),
            Self::ResumeQueue => text::enqueue_and_resume(),
        }
    }
}

#[derive(IntoElement)]
pub struct PermissionPrompt {
    id: ElementId,
    child: AnyElement,
}

impl PermissionPrompt {
    pub fn new(id: impl Into<ElementId>, child: impl IntoElement) -> Self {
        Self { id: id.into(), child: child.into_any_element() }
    }
}

impl RenderOnce for PermissionPrompt {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let motion = cx.theme().motion_tokens();
        let distance = motion.distance_short;
        let transition =
            Transition::new(motion.duration_normal).easing(motion.easing_enter.clone());
        let presence = Presence::new(self.id, true).transition(transition).sample(window, cx);
        div().w_full().child(
            div()
                .relative()
                .top(distance * (1. - presence.progress))
                .opacity(presence.progress)
                .child(self.child),
        )
    }
}

pub struct ComposerButtons {
    send: ClickHandler,
    pick_attachments: ClickHandler,
    dictation: Option<AnyElement>,
    stop: Option<(bool, ClickHandler)>,
}

impl ComposerButtons {
    pub fn new(
        send: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        pick_attachments: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            send: Box::new(send),
            pick_attachments: Box::new(pick_attachments),
            dictation: None,
            stop: None,
        }
    }

    #[cfg(target_os = "macos")]
    pub fn with_dictation(mut self, button: impl IntoElement) -> Self {
        self.dictation = Some(button.into_any_element());
        self
    }

    pub fn with_stop(
        mut self,
        stopping: bool,
        stop: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.stop = Some((stopping, Box::new(stop)));
        self
    }
}

type PasteHandler = Box<dyn Fn(&ClipboardItem, &mut Window, &mut App) -> bool>;
type DropHandler = Box<dyn Fn(&ExternalPaths, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct ComposerInput {
    input: Entity<TextareaState>,
    palette: Palette,
    mode: SendMode,
    buttons: ComposerButtons,
    send_enabled: bool,
    attachments_enabled: bool,
    paste: Option<PasteHandler>,
    drop: Option<DropHandler>,
}

impl ComposerInput {
    pub fn new(
        input: &Entity<TextareaState>,
        palette: Palette,
        mode: SendMode,
        buttons: ComposerButtons,
    ) -> Self {
        Self {
            input: input.clone(),
            palette,
            mode,
            buttons,
            send_enabled: false,
            attachments_enabled: false,
            paste: None,
            drop: None,
        }
    }

    pub fn send_enabled(mut self, enabled: bool) -> Self {
        self.send_enabled = enabled;
        self
    }

    pub fn attachments_enabled(mut self, enabled: bool) -> Self {
        self.attachments_enabled = enabled;
        self
    }

    pub fn on_paste(
        mut self,
        paste: impl Fn(&ClipboardItem, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.paste = Some(Box::new(paste));
        self
    }

    pub fn on_drop(
        mut self,
        drop: impl Fn(&ExternalPaths, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.drop = Some(Box::new(drop));
        self
    }
}

impl RenderOnce for ComposerInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            input,
            palette: p,
            mode,
            buttons,
            send_enabled,
            attachments_enabled,
            paste,
            drop,
        } = self;
        let placeholder = text::message_placeholder();
        if input.read(cx).presentation().placeholder().as_str() != placeholder {
            input.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
        }
        let input_focused = input.read(cx).focus_handle(cx).is_focused(window);
        div()
            .id("multimodal-composer")
            .when_some(drop, |composer, drop| composer.on_drop(drop))
            .when(attachments_enabled, |composer| {
                composer.drag_over::<ExternalPaths>(|style, _, _, cx| {
                    style.border_color(cx.theme().primary)
                })
            })
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded(cx.theme().radius_2xl())
            .border_1()
            .border_color(p.border())
            .when(input_focused, |surface| surface.border_color(cx.theme().ring))
            .bg(p.input())
            .child(
                div().id("composer-input").w_full().min_w_0().child(
                    Textarea::new(&input)
                        .appearance(false)
                        .bordered(false)
                        .aria_label(text::message())
                        .rounded(cx.theme().radius)
                        .text_size(typography::body_size())
                        .w_full()
                        .when_some(paste, |textarea, paste| textarea.on_paste(paste)),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .min_w_0()
                    .when_some(buttons.stop, |composer, (stopping, stop)| {
                        composer.child(
                            Button::new("stop")
                                .ghost()
                                .small()
                                .rounded(cx.theme().radius)
                                .text_color(p.muted())
                                .icon(IconName::Square)
                                .label(if stopping { text::stopping() } else { text::stop() })
                                .accessibility_label(text::stop_response())
                                .disabled(stopping)
                                .on_click(stop),
                        )
                    })
                    .child(
                        Button::new("add-attachments")
                            .ghost()
                            .icon(IconName::Paperclip)
                            .accessibility_label(text::add_attachments())
                            .tooltip(text::attachment_tooltip())
                            .small()
                            .rounded(cx.theme().radius)
                            .text_color(p.muted())
                            .disabled(!attachments_enabled)
                            .on_click(buttons.pick_attachments),
                    )
                    .children(buttons.dictation)
                    .child(
                        Button::new("send")
                            .primary()
                            .small()
                            .rounded(cx.theme().radius)
                            .icon(IconName::Send)
                            .map(|button| match mode {
                                SendMode::Send => button.size_8(),
                                _ => button.label(mode.label()),
                            })
                            .accessibility_label(mode.accessibility_label())
                            .disabled(!send_enabled)
                            .on_click(buttons.send),
                    ),
            )
    }
}
