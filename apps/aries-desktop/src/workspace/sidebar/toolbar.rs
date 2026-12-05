use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants, Toggle};
use gpui_kit::component::{Disableable, Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::workspace as text;
use crate::workspace::SessionView;
use crate::workspace::settings::palette::Palette;
use crate::workspace::sidebar::Sidebar;

pub struct SessionToolbar<'a> {
    sidebar: &'a Sidebar,
    owner: &'a SessionView,
}

impl<'a> SessionToolbar<'a> {
    pub fn new(sidebar: &'a Sidebar, owner: &'a SessionView) -> Self {
        Self { sidebar, owner }
    }
    pub fn render_session_toolbar(
        &self,
        p: Palette,
        cx: &mut Context<SessionView>,
    ) -> impl IntoElement {
        let list = &self.sidebar.list();
        div()
            .flex()
            .items_center()
            .justify_between()
            .flex_shrink_0()
            .pl_2()
            .mb_1()
            .text_xs()
            .text_color(p.muted())
            .child(text::conversations())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(self.owner.management().capabilities().archive.is_some(), |toolbar| {
                        toolbar.child(
                            Toggle::new("show-archived-sessions")
                                .label(text::archived())
                                .checked(list.show_archived())
                                .small()
                                .disabled(
                                    self.owner.management().is_pending()
                                        || self.owner.deletion().is_busy()
                                        || !list.is_supported(),
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.with_sidebar(|sidebar| sidebar.toggle_archived());
                                    this.refresh_sessions(cx);
                                    this.sync_sidebar_rows(cx);
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        Button::new("expand-all-sessions")
                            .icon(Icon::new(IconName::ListChevronsUpDown).size(rems(0.875)))
                            .tooltip(text::expand_all())
                            .accessibility_label(text::expand_all_projects())
                            .ghost()
                            .small()
                            .text_color(p.muted())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let directory = this.directory().to_owned();
                                this.with_sidebar(|sidebar| {
                                    sidebar.list_mut().expand_all();
                                    sidebar.list_mut().expand_project(&directory);
                                });
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("collapse-all-sessions")
                            .icon(Icon::new(IconName::ListChevronsDownUp).size(rems(0.875)))
                            .tooltip(text::collapse_all())
                            .accessibility_label(text::collapse_all_projects())
                            .ghost()
                            .small()
                            .text_color(p.muted())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.with_sidebar(|sidebar| sidebar.collapse_all());
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("locate-current-session")
                            .icon(Icon::new(IconName::LocateFixed).size(rems(0.875)))
                            .tooltip(text::locate_session())
                            .accessibility_label(text::locate_session())
                            .ghost()
                            .small()
                            .text_color(p.muted())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.locate_current_session(window, cx);
                            })),
                    )
                    .child(
                        Button::new("refresh-sessions")
                            .icon(Icon::new(IconName::RefreshCw).size(rems(0.875)))
                            .tooltip(text::refresh_sessions())
                            .accessibility_label(text::refresh_sessions())
                            .ghost()
                            .small()
                            .text_color(p.muted())
                            .disabled(
                                list.is_loading()
                                    || !list.is_supported()
                                    || self.owner.execution().is_disconnected()
                                    || self.owner.deletion().is_busy()
                                    || self.owner.management().is_pending()
                                    || self.owner.execution().is_loading(),
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.refresh_sessions(cx))),
                    ),
            )
    }
}
