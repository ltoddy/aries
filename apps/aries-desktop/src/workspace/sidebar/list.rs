use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::workspace as text;
use crate::workspace::SessionView;
use crate::workspace::settings::palette::Palette;
use crate::workspace::sidebar::Sidebar;
use crate::workspace::sidebar::project::ProjectView;
use crate::workspace::sidebar::toolbar::SessionToolbar;

pub struct SessionListView<'a> {
    sidebar: &'a Sidebar,
    owner: &'a SessionView,
}

impl<'a> SessionListView<'a> {
    pub fn new(sidebar: &'a Sidebar, owner: &'a SessionView) -> Self {
        Self { sidebar, owner }
    }
    pub fn render_sessions(
        &self,
        p: Palette,
        _window: &mut Window,
        cx: &mut Context<SessionView>,
    ) -> impl IntoElement {
        let list = &self.sidebar.list();
        let groups = self.sidebar.motion().projects();
        let empty = groups.is_empty();
        let (playground, conversations): (Vec<_>, Vec<_>) =
            groups.into_iter().partition(|(cwd, _)| self.sidebar.is_playground(cwd));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div().px_2().child(
                    SessionToolbar::new(self.sidebar, self.owner).render_session_toolbar(p, cx),
                ),
            )
            .when(self.owner.management().is_pending(), |list| {
                list.child(
                    div()
                        .px_4()
                        .py_1()
                        .text_xs()
                        .text_color(p.muted())
                        .child(text::updating_sessions()),
                )
            })
            .child(
                div()
                    .id("session-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(self.sidebar.scroll())
                    .pl_2()
                    .pr(Scrollbar::width())
                    .pb_2()
                    .children(conversations.into_iter().map(|(cwd, sessions)| {
                        ProjectView::new(self.sidebar, self.owner)
                            .render_project(cwd, &sessions, p, cx)
                    }))
                    .when(!playground.is_empty(), |list| {
                        list.child(
                            div()
                                .px_2()
                                .pt_2()
                                .pb_1()
                                .text_xs()
                                .text_color(p.muted())
                                .child(text::playground()),
                        )
                        .children(playground.into_iter().map(
                            |(cwd, sessions)| {
                                ProjectView::new(self.sidebar, self.owner)
                                    .render_project(cwd, &sessions, p, cx)
                            },
                        ))
                    })
                    .when(list.is_loading(), |list| {
                        list.child(
                            div()
                                .p_2()
                                .text_xs()
                                .text_color(p.muted())
                                .child(text::loading_sessions()),
                        )
                    })
                    .when(list.is_unsupported(), |list| {
                        list.child(
                            div()
                                .p_2()
                                .text_xs()
                                .text_color(p.muted())
                                .child(text::sessions_unsupported()),
                        )
                    })
                    .when(
                        list.is_supported()
                            && !list.is_loading()
                            && list.error().is_none()
                            && empty,
                        |list| {
                            list.child(div().p_2().text_xs().text_color(p.muted()).child(
                                if self.sidebar.list().show_archived() {
                                    text::no_archived_sessions()
                                } else {
                                    text::no_past_sessions()
                                },
                            ))
                        },
                    ),
            )
            .child(Scrollbar::vertical(self.sidebar.scroll()).id("session-list-scrollbar"))
    }
}
