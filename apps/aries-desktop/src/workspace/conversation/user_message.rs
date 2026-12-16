use std::cell::Cell;
use std::mem;
use std::rc::Rc;

use agent_client_protocol::v1::schema::{CursorId, SessionId};
use gpui_kit::assets::IconName;
use gpui_kit::base::SelectableText;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::copy::copy_button;
use crate::i18n::{conversation as text, session as session_text};
use crate::workspace::conversation::attachment::Attachment;
use crate::workspace::conversation::media::MessageImages;
use crate::workspace::conversation::model::Message;
use crate::workspace::settings::palette::Palette;
use crate::workspace::settings::typography;
use crate::workspace::{SessionView, UserAvatar};

const LINE_HEIGHT_REM: f32 = 1.5;
const PREVIEW_LINES: f32 = 5.;
const FADE_HEIGHT_LINES: f32 = 2.;
const FADE_OPAQUE_AT: f32 = 0.8;
const CLICK_SLOP: f64 = 2.;

#[derive(IntoElement)]
pub struct UserMessage {
    index: usize,
    text: SharedString,
    attachments: Vec<AnyElement>,
    palette: Palette,
    session: WeakEntity<SessionView>,
    rewind: Option<(SessionId, CursorId)>,
    expanded: bool,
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
        UserMessage::new(index, text, attachments, p, session)
    }

    pub fn with_rewind(mut self, session_id: &SessionId, cursor_id: &CursorId) -> Self {
        self.rewind = Some((session_id.clone(), cursor_id.clone()));
        self
    }

    pub fn expanded(mut self) -> Self {
        self.expanded = true;
        self
    }

    fn new(
        index: usize,
        text: SharedString,
        attachments: Vec<AnyElement>,
        palette: Palette,
        session: WeakEntity<SessionView>,
    ) -> Self {
        Self { index, text, attachments, palette, session, rewind: None, expanded: false }
    }
}

impl RenderOnce for UserMessage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { index, text, attachments, palette: p, session, rewind, expanded } = self;
        let message = text.clone();
        let copy = (!message.is_empty()).then(|| {
            copy_button(("copy-message", index), message.clone(), text::copy_user_message())
        });
        let rewind = rewind.map(|(session_id, cursor_id)| {
            rewind_button(index, session_id, cursor_id, session.clone(), cx)
        });
        let bubble = div()
            .id(("user-message-bubble", index))
            .min_w_0()
            .max_w(relative(0.8))
            .px_3()
            .py_1()
            .rounded(cx.theme().radius_lg)
            .bg(p.bubble())
            .flex()
            .flex_col()
            .gap_1()
            .children(attachments);
        let (bubble, collapse_button) = if text.is_empty() {
            (bubble.into_any_element(), None)
        } else {
            let prompt = div()
                .whitespace_normal()
                .text_size(typography::body_size())
                .line_height(rems(LINE_HEIGHT_REM))
                .flex_shrink_0()
                .child(SelectableText::new(("user-message-text", index), text));
            let line_height = window.pixel_snap(rems(LINE_HEIGHT_REM).to_pixels(window.rem_size()));
            let limit = line_height * PREVIEW_LINES;
            let layout_id = Rc::new(Cell::new(None));
            let body = div()
                .when(!expanded, |body| body.max_h(limit).overflow_hidden())
                .flex()
                .flex_col()
                .child(PromptLayout::text(prompt.into_any_element(), layout_id.clone()));
            let interaction = window
                .use_keyed_state(("user-message-disclosure", index), cx, |_, cx| {
                    BubbleInteraction::new(cx.focus_handle().tab_stop(true))
                })
                .read(cx)
                .clone();
            let disclosure = Disclosure::new(index, session, interaction, p, expanded);
            let collapse_button = expanded.then(|| {
                PromptLayout::collapse_button(
                    disclosure.collapse_button(),
                    layout_id.clone(),
                    limit,
                )
            });
            (
                PromptPreview::new(
                    bubble.child(body).into_any_element(),
                    layout_id,
                    disclosure,
                    line_height,
                )
                .into_any_element(),
                collapse_button,
            )
        };
        div()
            .id(("message", index))
            .aria_label(text::user_message())
            .aria_value(message)
            .group("user-message")
            .w_full()
            .flex()
            .items_start()
            .justify_end()
            .gap_1()
            .when(copy.is_some() || rewind.is_some(), |row| {
                row.child(
                    div()
                        .h_6()
                        .self_end()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .when_some(collapse_button, |actions, button| actions.gap_1().child(button))
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .opacity(0.45)
                                .group_hover("user-message", |this| this.opacity(1.))
                                .children(rewind)
                                .children(copy),
                        ),
                )
            })
            .child(bubble)
            .when_some(cx.try_global::<UserAvatar>(), |row, avatar| row.child(avatar.element()))
            .into_any_element()
    }
}

fn rewind_button(
    index: usize,
    session_id: SessionId,
    cursor_id: CursorId,
    view: WeakEntity<SessionView>,
    cx: &App,
) -> Button {
    let available = view
        .upgrade()
        .is_some_and(|view| view.read(cx).is_rewind_available(index, &session_id, &cursor_id));
    let label = session_text::rewind_from_message();
    let id = ElementId::from(format!("rewind-message:{session_id}"));
    Button::new((id, cursor_id.to_string()))
        .icon(IconName::Rewind)
        .ghost()
        .xsmall()
        .accessibility_label(label)
        .tooltip(if available { label } else { session_text::rewind_unavailable() })
        .disabled(!available)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            let _ = view.update(cx, |this, cx| {
                this.open_rewind_dialog(index, &session_id, &cursor_id, window, cx);
            });
        })
}

struct PromptPreview {
    bubble: AnyElement,
    text_layout: Rc<Cell<Option<LayoutId>>>,
    disclosure: Option<Disclosure>,
    line_height: Pixels,
}

impl PromptPreview {
    fn new(
        bubble: AnyElement,
        text_layout: Rc<Cell<Option<LayoutId>>>,
        disclosure: Disclosure,
        line_height: Pixels,
    ) -> Self {
        Self { bubble, text_layout, disclosure: Some(disclosure), line_height }
    }
}

impl Element for PromptPreview {
    type RequestLayoutState = ();
    type PrepaintState = Option<(Option<PaintQuad>, PointerPress)>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.bubble.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let disclosure = self.disclosure.take().and_then(|disclosure| {
            if !prompt_overflows(self.text_layout.get(), self.line_height * PREVIEW_LINES, window) {
                return None;
            }
            let fade = (!disclosure.expanded)
                .then(|| disclosure.fade(bounds, self.line_height * FADE_HEIGHT_LINES, cx));
            let press = disclosure.interaction.press.clone();
            let bubble = self.bubble.downcast_mut::<Stateful<Div>>()?;
            let inner = mem::replace(bubble, div().id(("user-message-bubble", disclosure.index)));
            *bubble = disclosure.bind(inner, cx);
            Some((fade, press))
        });
        self.bubble.prepaint(window, cx);
        disclosure
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        disclosure: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.bubble.paint(window, cx);
        if let Some((fade, press)) = disclosure.take() {
            if let Some(fade) = fade {
                window.paint_quad(fade);
            }
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, _| {
                if phase.capture()
                    && event.pressed_button == Some(MouseButton::Left)
                    && press
                        .get()
                        .is_some_and(|origin| (event.position - origin).magnitude() > CLICK_SLOP)
                {
                    press.set(None);
                }
            });
        }
    }
}

type PointerPress = Rc<Cell<Option<Point<Pixels>>>>;

#[derive(Clone)]
struct BubbleInteraction {
    focus: FocusHandle,
    press: PointerPress,
}

impl BubbleInteraction {
    fn new(focus: FocusHandle) -> Self {
        Self { focus, press: Rc::default() }
    }
}

struct Disclosure {
    index: usize,
    session: WeakEntity<SessionView>,
    interaction: BubbleInteraction,
    palette: Palette,
    expanded: bool,
}

impl Disclosure {
    fn new(
        index: usize,
        session: WeakEntity<SessionView>,
        interaction: BubbleInteraction,
        palette: Palette,
        expanded: bool,
    ) -> Self {
        Self { index, session, interaction, palette, expanded }
    }

    fn collapse_button(&self) -> Button {
        let index = self.index;
        let session = self.session.clone();
        let focus = self.interaction.focus.clone();
        let label = text::collapse_user_message();
        Button::new(("collapse-user-message", index))
            .icon(IconName::ChevronUp)
            .ghost()
            .xsmall()
            .accessibility_label(label)
            .tooltip(label)
            .on_click(move |event, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    focus.focus(window, cx);
                }
                toggle_user_message(&session, index, cx);
            })
    }

    fn bind(self, bubble: Stateful<Div>, cx: &App) -> Stateful<Div> {
        let ring = cx.theme().ring;
        let press = self.interaction.press.clone();
        let label =
            if self.expanded { text::collapse_user_message() } else { text::expand_user_message() };
        bubble
            .role(Role::Button)
            .aria_label(label)
            .aria_expanded(self.expanded)
            .track_focus(&self.interaction.focus)
            .focus_visible(move |style| style.border_1().border_color(ring))
            .capture_any_mouse_down(move |event, _, _| {
                press.set((event.button == MouseButton::Left).then_some(event.position));
            })
            .on_click(move |event, _, cx| {
                if let ClickEvent::Mouse(mouse) = event
                    && (self.interaction.press.take() != Some(mouse.down.position)
                        || mouse.up.click_count != 1
                        || mouse.up.modifiers.shift
                        || (mouse.up.position - mouse.down.position).magnitude() > CLICK_SLOP)
                {
                    return;
                }
                toggle_user_message(&self.session, self.index, cx);
            })
    }

    fn fade(&self, bounds: Bounds<Pixels>, height: Pixels, cx: &App) -> PaintQuad {
        let radius = cx.theme().radius_lg;
        let color = self.palette.bubble();
        quad(
            Bounds::new(
                point(bounds.left(), bounds.bottom() - height),
                size(bounds.size.width, height),
            ),
            Corners::all(radius),
            linear_gradient(
                180.,
                linear_color_stop(color.opacity(0.), 0.),
                linear_color_stop(color, FADE_OPAQUE_AT),
            ),
            Edges::default(),
            transparent_black(),
            BorderStyle::default(),
        )
    }
}

fn toggle_user_message(session: &WeakEntity<SessionView>, index: usize, cx: &mut App) {
    let _ = session.update(cx, |this, cx| {
        this.with_timeline(|timeline, _, _| timeline.toggle_user_message(index));
        cx.notify();
    });
}

fn prompt_overflows(layout_id: Option<LayoutId>, limit: Pixels, window: &mut Window) -> bool {
    layout_id.is_some_and(|id| window.layout_bounds(id).size.height > limit)
}

struct PromptLayout {
    content: AnyElement,
    layout_id: Rc<Cell<Option<LayoutId>>>,
    kind: PromptLayoutKind,
}

enum PromptLayoutKind {
    Text,
    CollapseButton { preview_height: Pixels },
}

impl PromptLayout {
    fn text(content: AnyElement, layout_id: Rc<Cell<Option<LayoutId>>>) -> Self {
        Self { content, layout_id, kind: PromptLayoutKind::Text }
    }

    fn collapse_button(
        button: Button,
        layout_id: Rc<Cell<Option<LayoutId>>>,
        preview_height: Pixels,
    ) -> Self {
        Self {
            content: button.into_any_element(),
            layout_id,
            kind: PromptLayoutKind::CollapseButton { preview_height },
        }
    }
}

impl Element for PromptLayout {
    type RequestLayoutState = ();
    type PrepaintState = bool;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let id = self.content.request_layout(window, cx);
        if let PromptLayoutKind::Text = self.kind {
            self.layout_id.set(Some(id));
        }
        (id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let visible = match self.kind {
            PromptLayoutKind::Text => true,
            PromptLayoutKind::CollapseButton { preview_height } => {
                prompt_overflows(self.layout_id.get(), preview_height, window)
            },
        };
        if visible {
            self.content.prepaint(window, cx);
        }
        visible
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        visible: &mut bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if *visible {
            self.content.paint(window, cx);
        }
    }
}
