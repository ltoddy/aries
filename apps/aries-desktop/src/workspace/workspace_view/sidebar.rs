use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

use crate::workspace::settings::SettingsButton;
use crate::workspace::settings::palette::Palette;
use crate::workspace::sidebar::{FooterAction, SidebarFooter};
use crate::workspace::workspace_view::surface::{sidebar_width_range, workspace_size};
use crate::workspace::workspace_view::{Pane, WorkspaceView};

impl WorkspaceView {
    pub fn select_sidebar_pane(&mut self, pane: Pane, window: &mut Window, cx: &mut Context<Self>) {
        let pane = if pane.is_available(self, cx) { pane } else { Pane::sessions() };
        self.sidebar_pane = pane;
        self.sidebar_visible = true;
        pane.prepare(self, cx);
        let view = cx.weak_entity();
        let revision = self.file_navigation_revision;
        let active_id = self.active_id();
        window.on_next_frame(move |window, cx| {
            let _ = view.update(cx, |this, cx| {
                if this.sidebar_pane != pane
                    || !this.sidebar_visible
                    || this.file_navigation_revision != revision
                    || this.active_id() != active_id
                {
                    return;
                }
                if sidebar_width_range(workspace_size(window).width, cx.theme().font_size).is_none()
                {
                    this.sidebar_toggle_focus_handle.focus(window, cx);
                } else {
                    pane.focus(this, window, cx);
                }
            });
        });
        cx.notify();
    }

    pub fn render_sidebar(
        &self,
        style: StyleRefinement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pane = self.active_sidebar_pane(cx);
        div()
            .size_full()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(self.render_sidebar_tabs(cx))
            .child(div().flex_1().min_h_0().min_w_0().child(pane.render(self, style, window, cx)))
            .child(self.sidebar_footer(cx.weak_entity(), Palette::new(cx.theme().mode)))
            .into_any_element()
    }

    pub fn sidebar_footer(&self, host: WeakEntity<Self>, p: Palette) -> SidebarFooter {
        let settings = SettingsButton::new(Some(host.clone()), p, self.is_settings_visible());
        SidebarFooter::new(p, settings)
            .extensions(
                footer_action(host.clone(), Self::open_extensions)
                    .selected(self.is_extensions_visible()),
            )
            .usage(footer_action(host, Self::open_usage).selected(self.is_usage_visible()))
    }

    fn render_sidebar_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs: Vec<_> =
            Pane::all().into_iter().filter(|pane| pane.is_available(self, cx)).collect();
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap_1()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().sidebar_border)
            .children(tabs.into_iter().map(|pane| pane.render_tab(self, cx)))
    }

    pub fn active_sidebar_pane(&self, cx: &App) -> Pane {
        if self.sidebar_pane.is_available(self, cx) { self.sidebar_pane } else { Pane::sessions() }
    }

    pub fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_visible = !self.sidebar_visible;
        if !self.sidebar_visible && self.sidebar_focus_handle.contains_focused(window, cx) {
            self.focus_handle.focus(window, cx);
        }
        cx.notify();
    }
}

fn footer_action(
    host: WeakEntity<WorkspaceView>,
    open: fn(&mut WorkspaceView, &mut Window, &mut Context<WorkspaceView>),
) -> FooterAction {
    FooterAction::new(move |window, cx| {
        let host = host.clone();
        window.defer(cx, move |window, cx| {
            let _ = host.update(cx, |host, cx| open(host, window, cx));
        });
    })
}
