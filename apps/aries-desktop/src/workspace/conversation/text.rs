use std::collections::hash_map::DefaultHasher;
use std::f32::consts::FRAC_PI_2;
use std::hash::{Hash, Hasher};

use gpui_kit::assets::IconName;
use gpui_kit::base::motion::{self, Transition};
use gpui_kit::base::text::CodeBlock;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::*;

use crate::workspace::SessionView;
use crate::workspace::files::OpenFile;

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
        .accessibility_label(format!("打开文件：{label}"))
        .label(label)
        .on_click(move |_, window, cx| {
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

pub fn code_block_actions(
    namespace: impl std::fmt::Display,
    code_block: &CodeBlock,
    muted: Hsla,
) -> AnyElement {
    let code = SharedString::from(code_block.code().to_string());
    let mut hasher = DefaultHasher::new();
    code.hash(&mut hasher);
    let id = SharedString::from(format!("{namespace}:copy-code:{}", hasher.finish()));
    let lang =
        code_block.lang().map(|lang| div().text_xs().text_color(muted).child(lang.to_string()));
    div()
        .flex()
        .items_center()
        .gap_1()
        .children(lang)
        .child(Clipboard::new(id).value(code).accessibility_label("复制代码"))
        .into_any_element()
}

pub fn link_handler(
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
