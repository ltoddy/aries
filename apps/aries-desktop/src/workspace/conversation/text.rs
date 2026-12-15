use std::f32::consts::FRAC_PI_2;

use gpui_kit::assets::IconName;
use gpui_kit::base::motion::{self, Transition};
use gpui_kit::base::text::CodeBlock;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::copy::{copy_button, copy_id};
use crate::i18n::conversation as text;
use crate::workspace::SessionView;
use crate::workspace::files::OpenFile;
use crate::workspace::settings::typography;

pub fn single_line(text: impl AsRef<str>) -> String {
    text.as_ref().split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn file_button(
    id: impl Into<ElementId>,
    label: String,
    target: OpenFile,
    session: WeakEntity<SessionView>,
) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .max_w_full()
        .min_w_0()
        .icon(IconName::FileText)
        .accessibility_label(text::open_file(&label))
        .label(label)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            let _ = session.update(cx, |this, cx| this.open_file(target.clone(), window, cx));
        })
}

#[derive(IntoElement)]
pub struct DisclosureChevron {
    id: ElementId,
    expanded: bool,
}

impl DisclosureChevron {
    pub fn new(id: impl Into<ElementId>, expanded: bool) -> Self {
        Self { id: id.into(), expanded }
    }
}

impl RenderOnce for DisclosureChevron {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let motion = cx.theme().motion_tokens();
        let rotation = motion::transition(
            (self.id, "chevron"),
            if self.expanded { FRAC_PI_2 } else { 0. },
            Transition::new(motion.duration_fast).easing(motion.easing_move.clone()),
            window,
            cx,
        );
        Icon::new(IconName::ChevronRight)
            .rotate(radians(rotation))
            .size(rems(0.875))
            .flex_shrink_0()
    }
}

pub fn transcript_markdown(
    view: TextView,
    namespace: impl std::fmt::Display + Send + Sync + 'static,
    session: Option<WeakEntity<SessionView>>,
    code_color: Option<Hsla>,
) -> TextView {
    typography::style_markdown(view)
        .selectable(true)
        .scrollable(false)
        .when_some(session, |view, session| view.on_link_click(link_handler(session)))
        .w_full()
        .code_block_actions(move |code_block, _, cx| {
            code_block_actions(
                &namespace,
                code_block,
                code_color.unwrap_or_else(|| cx.theme().muted_foreground),
            )
        })
}

fn code_block_actions(
    namespace: impl std::fmt::Display,
    code_block: &CodeBlock,
    muted: Hsla,
) -> AnyElement {
    let code = SharedString::from(code_block.code().to_string());
    let id = copy_id(namespace, &code);
    let lang =
        code_block.lang().map(|lang| div().text_xs().text_color(muted).child(lang.to_string()));
    div()
        .flex()
        .items_center()
        .gap_1()
        .children(lang)
        .child(copy_button(id, code, text::copy_code()))
        .into_any_element()
}

fn link_handler(
    session: WeakEntity<SessionView>,
) -> impl Fn(&SharedString, &ClickEvent, &mut Window, &mut App) + Send + Sync + 'static {
    move |url, event, window, cx| {
        let activate = match event {
            ClickEvent::Mouse(click) => {
                matches!(click.up.button, MouseButton::Left | MouseButton::Middle)
            },
            ClickEvent::Keyboard(_) => true,
            ClickEvent::Touch(click) => !click.long_press,
        };
        if !activate {
            return;
        }
        if !url.starts_with('#')
            && let Some(session) = session.upgrade()
            && let Some(target) = OpenFile::from_location(
                session.read(cx).execution().directory().to_owned(),
                url.as_ref(),
            )
        {
            session.update(cx, |this, cx| this.open_file(target, window, cx));
        } else {
            cx.open_url(url);
        }
    }
}
