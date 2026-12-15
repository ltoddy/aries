use gpui_kit::assets::IconName;
use gpui_kit::base::SelectableText;
use gpui_kit::base::motion::{self, Transition};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::i18n::session as text;
use crate::workspace::settings::palette::Palette;
use crate::workspace::{SessionView, number};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionState {
    Disconnected,
    Deleting,
    Updating,
    Stopping,
    Permission,
    Connecting,
    ChoosingProject,
    Loading,
    Creating,
    Configuring,
    Running,
    Failed,
    Idle,
}

impl ExecutionState {
    pub fn updating() -> Self {
        Self::Updating
    }
    pub fn loading() -> Self {
        Self::Loading
    }
    pub fn disconnected() -> Self {
        Self::Disconnected
    }
    pub fn idle() -> Self {
        Self::Idle
    }
    pub fn render_indicator(self, p: Palette) -> AnyElement {
        let indicator = match self {
            Self::Idle => None,
            Self::Disconnected | Self::Failed => Some(
                Icon::new(IconName::CircleX).size_3().text_color(p.danger()).into_any_element(),
            ),
            Self::Permission => Some(
                Icon::new(IconName::CircleQuestionMark)
                    .size_3()
                    .text_color(p.foreground())
                    .into_any_element(),
            ),
            Self::ChoosingProject => {
                Some(Icon::new(IconName::Folder).size_3().text_color(p.muted()).into_any_element())
            },
            _ => Some(Spinner::new().small().color(p.muted()).into_any_element()),
        };
        div()
            .size_4()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .children(indicator)
            .into_any_element()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Disconnected => text::disconnected(),
            Self::Deleting => text::deleting(),
            Self::Updating => text::updating(),
            Self::Stopping => text::stopping(),
            Self::Permission => text::waiting(),
            Self::Connecting => text::connecting(),
            Self::ChoosingProject => text::choosing_project(),
            Self::Loading => text::loading(),
            Self::Creating => text::creating(),
            Self::Configuring => text::configuring(),
            Self::Running => text::running(),
            Self::Failed => text::failed(),
            Self::Idle => text::idle(),
        }
    }
}

pub fn render_execution_context(
    owner: &SessionView,
    p: Palette,
    cx: &Context<SessionView>,
) -> impl IntoElement {
    let selected =
        owner.execution().session_id().is_some() || owner.execution().directory_selected();
    let project = if selected {
        owner
            .execution()
            .directory()
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| owner.execution().directory().display().to_string())
    } else {
        text::choose_project().into()
    };
    let mut directory = if selected {
        text::working_directory(owner.execution().directory().display())
    } else if cfg!(target_os = "macos") {
        text::new_session_shortcut_hint("⌘N")
    } else {
        text::new_session_hint().to_owned()
    };
    let branch = selected.then_some(owner.git_panel().info()).flatten().map(|info| info.branch());
    if let Some(branch) = branch {
        directory.push('\n');
        directory.push_str(&text::git_branch(branch));
    }
    if let Some(id) = owner.execution().session_id() {
        directory.push('\n');
        directory.push_str(&text::session_id(id));
    }
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .min_w_0()
        .min_h_6()
        .text_xs()
        .text_color(p.muted())
        .child(
            div()
                .id("execution-project")
                .max_w_full()
                .min_w_0()
                .px_2()
                .py_1()
                .rounded(cx.theme().radius_lg)
                .bg(p.bubble())
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .aria_label(directory)
                .child(Icon::new(IconName::Folder).size_3().flex_shrink_0())
                .child(
                    div()
                        .min_w_0()
                        .max_w_full()
                        .whitespace_normal()
                        .child(SelectableText::new("execution-project-text", project)),
                )
                .when_some(branch, |row, branch| {
                    row.child(
                        div().min_w_0().max_w_full().whitespace_normal().child(
                            SelectableText::new("execution-branch-text", format!("· {branch}")),
                        ),
                    )
                })
                .when_some(owner.execution().session_id(), |row, id| {
                    row.child(
                        div()
                            .min_w_0()
                            .max_w_full()
                            .whitespace_normal()
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(SelectableText::new(
                                "execution-session-text",
                                format!("· {}", text::session_id(id)),
                            )),
                    )
                }),
        )
        .when(owner.system_prompt_available(), |row| {
            let loading = owner.system_prompt().is_loading();
            row.child(
                Button::new(("open-system-prompt", cx.entity_id()))
                    .icon(Icon::new(IconName::FileText).size(rems(0.875)))
                    .tooltip(if loading {
                        text::loading_system_prompt()
                    } else {
                        text::view_system_prompt()
                    })
                    .accessibility_label(text::view_system_prompt())
                    .ghost()
                    .small()
                    .text_color(p.muted())
                    .disabled(loading)
                    .on_click(
                        cx.listener(|this, _, window, cx| this.open_system_prompt(window, cx)),
                    ),
            )
        })
        .when_some(owner.execution().tokens(), |row, tokens| {
            row.child(TokenUsage {
                id: ElementId::NamedChild(
                    ElementId::from(("usage", cx.entity_id())).into(),
                    match owner.execution().session_id() {
                        Some(id) => format!("session:{id}").into(),
                        None => "no-session".into(),
                    },
                ),
                tokens,
            })
        })
}

#[derive(IntoElement)]
struct TokenUsage {
    id: ElementId,
    tokens: u64,
}

impl RenderOnce for TokenUsage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let digits = number::compact(self.tokens);
        let unit = text::tokens_unit(self.tokens);
        let duration = cx.theme().motion_tokens().duration_normal;
        let mut number = div().flex().font_family(cx.theme().mono_font_family.clone());
        for (ix, digit) in digits.bytes().enumerate() {
            if !digit.is_ascii_digit() {
                number = number
                    .child(div().h_4().line_height(rems(1.)).child(char::from(digit).to_string()));
                continue;
            }
            let place = digits.len() - ix - 1;
            let position = motion::transition(
                (self.id.clone(), SharedString::from(format!("digit-{place}"))),
                f32::from(digit - b'0'),
                Transition::new(duration),
                window,
                cx,
            );
            let lower = position.floor();
            let fraction = position - lower;
            number = number.child(div().relative().w(rems(0.5)).h_4().overflow_hidden().children(
                (0..=1).filter_map(|offset| {
                    let value = lower as u8 + offset;
                    (value <= 9).then(|| {
                        div()
                            .absolute()
                            .top(rems(f32::from(offset) - fraction))
                            .left_0()
                            .w_full()
                            .h_4()
                            .line_height(rems(1.))
                            .text_center()
                            .child(value.to_string())
                    })
                }),
            ));
        }
        div()
            .id(self.id)
            .flex_shrink_0()
            .ml_auto()
            .px_2()
            .py_1()
            .rounded(cx.theme().radius_full())
            .bg(cx.theme().muted)
            .text_color(cx.theme().muted_foreground)
            .flex()
            .items_center()
            .gap_1()
            .aria_label(text::token_count(digits, unit))
            .child(number)
            .child(unit)
    }
}
