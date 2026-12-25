use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::workspace::settings::palette::Palette;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentTabState {
    Inactive,
    Selected,
    Focused,
}

impl DocumentTabState {
    pub fn new(id: usize, selected_id: Option<usize>, active_id: Option<usize>) -> Self {
        if active_id == Some(id) {
            Self::Focused
        } else if selected_id == Some(id) {
            Self::Selected
        } else {
            Self::Inactive
        }
    }
}

pub struct ClosableTab {
    row: Stateful<Div>,
    select: Button,
    close: Button,
    label: Div,
}

impl ClosableTab {
    pub fn document(id: usize, width: Rems, p: Palette, state: DocumentTabState, cx: &App) -> Self {
        let ids = [("tab", id).into(), ("tab-button", id).into(), ("close-tab", id).into()];
        let tab = Self::new(ids, p.muted(), cx);
        let background = match state {
            DocumentTabState::Inactive => None,
            DocumentTabState::Selected => Some(p.tab_selected()),
            DocumentTabState::Focused => Some(cx.theme().tab_active),
        };
        let selected = background.is_some();
        Self {
            row: tab
                .row
                .w(width)
                .max_w_full()
                .when_some(background, |row, background| row.bg(background))
                .when(!selected, |row| row.hover(move |style| style.bg(p.hover()))),
            select: tab
                .select
                .custom(ButtonCustomVariant::new(cx).active(cx.theme().button_active)),
            label: tab
                .label
                .text_color(if selected { p.foreground() } else { p.muted() })
                .font_weight(match state {
                    DocumentTabState::Inactive => FontWeight::NORMAL,
                    DocumentTabState::Selected => FontWeight::SEMIBOLD,
                    DocumentTabState::Focused => FontWeight::BOLD,
                }),
            close: tab.close,
        }
    }

    pub fn terminal(id: EntityId, active: bool, cx: &App) -> Self {
        let theme = cx.theme();
        let tab = Self::new(terminal_tab_ids(id), theme.muted_foreground, cx);
        let width = rems(11.25);
        let foreground = if active { theme.tab_active_foreground } else { theme.tab_foreground };
        let hover = theme.accent;
        Self {
            row: tab
                .row
                .w(width)
                .min_w(width)
                .bg(if active { theme.tab_active } else { theme.tab })
                .when(!active, |row| row.hover(move |style| style.bg(hover))),
            select: tab.select.custom(
                ButtonCustomVariant::new(cx).foreground(foreground).hover(theme.transparent),
            ),
            label: tab.label.px_2().text_color(foreground),
            close: tab.close,
        }
    }

    fn new([row, select, close]: [ElementId; 3], muted: Hsla, cx: &App) -> Self {
        let radius = cx.theme().radius_tokens().md;
        Self {
            row: div()
                .id(row)
                .h_7()
                .flex_shrink_0()
                .pr_0p5()
                .gap_1()
                .flex()
                .items_center()
                .rounded(radius),
            select: Button::new(select).small().h_full().px_0().rounded(radius).flex_1().min_w_0(),
            close: Button::new(close)
                .icon(Icon::new(IconName::X).size(rems(0.6875)))
                .ghost()
                .xsmall()
                .flex_shrink_0()
                .text_color(muted)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()),
            label: div().min_w_0().flex_1().truncate().line_clamp(1).text_left().text_sm(),
        }
    }

    pub fn render(
        self,
        select: impl FnOnce(Button, Div) -> Button,
        close: impl FnOnce(Button) -> Button,
        on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let on_close = Rc::new(on_close);
        let close_tab = move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
            cx.stop_propagation();
            on_close(event, window, cx);
        };
        let close_button = close(self.close).on_click(close_tab.clone());
        self.row
            .on_aux_click(move |event, window, cx| {
                if event.is_middle_click() {
                    close_tab(event, window, cx);
                }
            })
            .child(select(self.select, self.label))
            .child(close_button)
    }
}

fn terminal_tab_ids(id: EntityId) -> [ElementId; 3] {
    [("terminal-tab", id).into(), ("terminal-tab-button", id).into(), ("close-terminal", id).into()]
}
