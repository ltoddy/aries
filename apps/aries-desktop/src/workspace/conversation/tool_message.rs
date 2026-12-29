use std::rc::Rc;

use agent_client_protocol::v1::schema::{SessionId, ToolCallId, ToolCallStatus, ToolKind};
use gpui_kit::assets::IconName;
use gpui_kit::base::motion::{self, Transition};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::i18n::conversation as text;
use crate::workspace::conversation::ClickHandler;
use crate::workspace::conversation::model::tool_call::ToolCallState;
use crate::workspace::conversation::subagent_link::SubagentLink;
use crate::workspace::conversation::timeline::SubagentSend;
use crate::workspace::settings::palette::Palette;

fn tool_icon(kind: ToolKind) -> IconName {
    match kind {
        ToolKind::Read => IconName::Eye,
        ToolKind::Edit => IconName::FilePenLine,
        ToolKind::Delete => IconName::Trash,
        ToolKind::Move => IconName::FileSymlink,
        ToolKind::Search => IconName::Search,
        ToolKind::Execute => IconName::SquareTerminal,
        ToolKind::Think => IconName::Brain,
        ToolKind::Fetch => IconName::Globe,
        ToolKind::SwitchMode => IconName::Settings,
        _ => IconName::Wrench,
    }
}

fn motion_id(
    prefix: &'static str,
    entity_id: EntityId,
    session_id: Option<&SessionId>,
    tool_call_id: &ToolCallId,
) -> ElementId {
    ElementId::NamedChild(
        ElementId::NamedChild(
            ElementId::from((prefix, entity_id)).into(),
            match session_id {
                Some(id) => format!("session:{id}").into(),
                None => "no-session".into(),
            },
        )
        .into(),
        tool_call_id.to_string().into(),
    )
}

#[derive(IntoElement)]
pub struct ToolMessage {
    index: usize,
    header: ToolHeader,
    content: AnyElement,
    on_toggle: ClickHandler,
    palette: Palette,
    subagent_send: Option<Rc<SubagentSend>>,
    subagent_link: Option<Rc<SubagentLink>>,
}

impl ToolMessage {
    pub fn from_tool(
        index: usize,
        tool: &ToolCallState,
        p: Palette,
        entity_id: EntityId,
        session_id: Option<&SessionId>,
        content: AnyElement,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let status = tool.status();
        let (status_label, status_icon) = match status {
            Some(ToolCallStatus::Pending) => (text::pending(), IconName::Clock),
            Some(ToolCallStatus::InProgress) => (text::in_progress(), IconName::LoaderCircle),
            Some(ToolCallStatus::Completed) => (text::completed(), IconName::CircleCheck),
            Some(ToolCallStatus::Failed) => (text::failed(), IconName::CircleX),
            _ => (text::unknown_status(), IconName::CircleQuestionMark),
        };
        let color = if status == Some(ToolCallStatus::Failed) { p.danger() } else { p.muted() };
        let title = crate::workspace::conversation::single_line(tool.title());
        let tool_call_id = &tool.call().tool_call_id;
        let status_icon = MessageStatusIcon::new(
            motion_id("tool-status-motion", entity_id, session_id, tool_call_id),
            status == Some(ToolCallStatus::InProgress),
            status == Some(ToolCallStatus::Completed),
            status_icon,
            color,
        );
        ToolMessage::new(
            index,
            ToolHeader::new(
                text::tool_status(tool.title(), status_label),
                title,
                tool_icon(tool.call().kind),
                status_icon,
            ),
            content,
            on_toggle,
            p,
        )
    }

    fn new(
        index: usize,
        header: ToolHeader,
        content: AnyElement,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        palette: Palette,
    ) -> Self {
        Self {
            index,
            header,
            content,
            on_toggle: Box::new(on_toggle),
            palette,
            subagent_send: None,
            subagent_link: None,
        }
    }

    pub fn with_subagent_send(mut self, send: Rc<SubagentSend>) -> Self {
        self.subagent_send = Some(send);
        self
    }

    pub fn with_subagent_link(mut self, link: Rc<SubagentLink>) -> Self {
        self.subagent_link = Some(link);
        self
    }
}

struct ToolHeader {
    label: String,
    title: String,
    icon: IconName,
    status_icon: MessageStatusIcon,
}

impl ToolHeader {
    fn new(label: String, title: String, icon: IconName, status_icon: MessageStatusIcon) -> Self {
        Self { label, title, icon, status_icon }
    }
}

impl RenderOnce for ToolMessage {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { index, header, content, on_toggle, palette: p, subagent_send, subagent_link } =
            self;
        let ToolHeader { label, title, icon, status_icon } = header;
        div()
            .id(("message", index))
            .aria_label(label)
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                Button::new(("tool-details", index))
                    .ghost()
                    .xsmall()
                    .w_full()
                    .h_6()
                    .px_0()
                    .text_color(p.muted())
                    .accessibility_label(text::view_raw_details())
                    .on_click(on_toggle)
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .text_left()
                            .child(div().flex_shrink_0().child(status_icon))
                            .child(Icon::new(icon).size(rems(0.875)).flex_shrink_0())
                            .child(div().flex_1().min_w_0().truncate().child(title).when_some(
                                subagent_send,
                                |title, send| {
                                    title.on_children_prepainted(move |children, window, _| {
                                        if let [text] = children.as_slice() {
                                            send.capture_source(*text, window);
                                        }
                                    })
                                },
                            ))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .child(Icon::new(IconName::Braces).size(rems(0.875))),
                            )
                            .when_some(subagent_link, |header, link| {
                                header.child(link.target(index))
                            }),
                    ),
            )
            .child(content)
            .into_any_element()
    }
}

#[derive(IntoElement)]
pub struct MessageStatusIcon {
    id: ElementId,
    running: bool,
    completed: bool,
    icon: IconName,
    color: Hsla,
}

impl MessageStatusIcon {
    pub fn new(id: ElementId, running: bool, completed: bool, icon: IconName, color: Hsla) -> Self {
        Self { id, running, completed, icon, color }
    }
}

impl RenderOnce for MessageStatusIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let motion = cx.theme().motion_tokens();
        let completion = motion::transition(
            (self.id, "completion"),
            if self.completed { 1. } else { 0. },
            Transition::new(motion.duration_fast).easing(motion.easing_enter.clone()),
            window,
            cx,
        );
        div().size(rems(0.875)).flex().items_center().justify_center().child(if self.running {
            Spinner::new().icon(self.icon).small().color(self.color).ease(linear).into_any_element()
        } else {
            Icon::new(self.icon)
                .size(rems(0.875))
                .text_color(self.color)
                .opacity(if self.completed { completion } else { 1. })
                .into_any_element()
        })
    }
}
