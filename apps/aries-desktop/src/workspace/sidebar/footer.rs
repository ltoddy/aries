use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Selectable, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::i18n::workspace as text;
use crate::workspace::settings::SettingsButton;
use crate::workspace::settings::palette::Palette;

#[derive(IntoElement)]
pub struct SidebarFooter {
    palette: Palette,
    settings: SettingsButton,
    extensions: FooterAction,
    usage: FooterAction,
}

impl SidebarFooter {
    pub fn new(palette: Palette, settings: SettingsButton) -> Self {
        Self {
            palette,
            settings,
            extensions: FooterAction::default(),
            usage: FooterAction::default(),
        }
    }

    pub fn extensions(mut self, action: FooterAction) -> Self {
        self.extensions = action;
        self
    }

    pub fn usage(mut self, action: FooterAction) -> Self {
        self.usage = action;
        self
    }
}

impl RenderOnce for SidebarFooter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex_shrink_0()
            .px_2()
            .py_2()
            .flex()
            .items_center()
            .gap_2()
            .child(self.settings)
            .child(
                self.extensions.render(
                    Button::new("open-extensions")
                        .icon(Icon::new(IconName::Bot).size(rems(0.9375)))
                        .tooltip(text::extensions())
                        .accessibility_label(text::open_extensions()),
                    self.palette,
                    cx,
                ),
            )
            .child(
                self.usage.render(
                    Button::new("open-usage")
                        .icon(Icon::new(IconName::ChartNoAxesColumn).size(rems(0.9375)))
                        .tooltip(text::usage())
                        .accessibility_label(text::open_usage()),
                    self.palette,
                    cx,
                ),
            )
    }
}

type Activate = Box<dyn Fn(&mut Window, &mut App)>;

#[derive(Default)]
pub struct FooterAction {
    selected: bool,
    on_activate: Option<Activate>,
}

impl FooterAction {
    pub fn new(on_activate: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self { selected: false, on_activate: Some(Box::new(on_activate)) }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn render(self, button: Button, p: Palette, cx: &App) -> Button {
        button
            .ghost()
            .small()
            .selected(self.selected)
            .bg(if self.selected { cx.theme().sidebar_accent } else { cx.theme().transparent })
            .text_color(if self.selected { p.foreground() } else { p.muted() })
            .disabled(self.on_activate.is_none())
            .when_some(self.on_activate, |button, on_activate| {
                button.on_click(move |_, window, cx| on_activate(window, cx))
            })
    }
}
