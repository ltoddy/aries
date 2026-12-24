use std::path::Path;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::workspace as text;
use crate::workspace::SessionView;
use crate::workspace::settings::palette::Palette;
use crate::workspace::sidebar::menu_trigger::sidebar_menu_trigger;
use crate::workspace::sidebar::motion::SidebarRow;
use crate::workspace::sidebar::session::SessionRowView;
use crate::workspace::sidebar::{SESSION_LIMIT, Sidebar};

pub struct ProjectView<'a> {
    sidebar: &'a Sidebar,
    owner: &'a SessionView,
}

impl<'a> ProjectView<'a> {
    pub fn new(sidebar: &'a Sidebar, owner: &'a SessionView) -> Self {
        Self { sidebar, owner }
    }
    pub fn render_project(
        &self,
        cwd: impl AsRef<Path>,
        sessions: &[&SidebarRow],
        p: Palette,
        cx: &mut Context<SessionView>,
    ) -> AnyElement {
        let cwd = cwd.as_ref();
        let list = &self.sidebar.list();

        let expanded = list.is_project_expanded(cwd);
        let count = sessions.len();
        let sessions_expanded = self.sidebar.is_sessions_expanded(cwd);
        let visible_count = if sessions_expanded { count } else { count.min(SESSION_LIMIT) };
        let directory = cwd.file_name().unwrap_or(cwd.as_os_str()).to_string_lossy();
        let path: Arc<Path> = Arc::from(cwd);
        let has_sessions = !sessions.is_empty();
        let delete_enabled = self.owner.can_manage_sessions()
            && self.owner.supports_session_deletion()
            && has_sessions;
        let view = cx.weak_entity();
        div()
            .mb_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new(SharedString::from(format!("cwd:{}", cwd.display())))
                            .ghost()
                            .small()
                            .px_2()
                            .rounded(cx.theme().radius)
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .justify_start()
                                    .gap_1()
                                    .text_left()
                                    .child(
                                        Icon::new(if expanded {
                                            IconName::FolderOpen
                                        } else {
                                            IconName::Folder
                                        })
                                        .size(rems(0.875))
                                        .flex_shrink_0(),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .child(format!("{directory} ({count})")),
                                    ),
                            )
                            .tooltip(cwd.to_string_lossy().into_owned())
                            .accessibility_label(if expanded {
                                text::collapse_directory(cwd.display())
                            } else {
                                text::expand_directory(cwd.display())
                            })
                            .on_click(cx.listener({
                                let path = Arc::clone(&path);
                                move |this, _, _, cx| {
                                    this.with_sidebar(|sidebar| {
                                        sidebar.list_mut().toggle_project(path.as_ref());
                                    });
                                    cx.notify();
                                }
                            })),
                    )
                    .when(self.owner.supports_session_deletion(), |project| {
                        let delete_anchor = format!("project:{}", cwd.display());
                        project.child(
                            div()
                                .relative()
                                .flex_shrink_0()
                                .child(sidebar_menu_trigger(
                                    SharedString::from(format!("project-menu:{}", cwd.display())),
                                    text::project_actions(),
                                    text::more_project_actions(cwd.display()),
                                    |button| button.disabled(!delete_enabled),
                                    {
                                        let delete_path = Arc::clone(&path);
                                        let delete_anchor = delete_anchor.clone();
                                        move |menu, _, cx| {
                                            let mut menu = menu;
                                            for days in [3, 7, 15] {
                                                let enabled = delete_enabled
                                                    && view.upgrade().is_some_and(|view| {
                                                        !view
                                                            .read(cx)
                                                            .old_session_ids(
                                                                delete_path.as_ref(),
                                                                days,
                                                            )
                                                            .is_empty()
                                                    });
                                                let view = view.clone();
                                                let path = Arc::clone(&delete_path);
                                                menu = menu.item(
                                                    PopupMenuItem::new(text::delete_old_sessions(
                                                        days,
                                                    ))
                                                    .icon(IconName::Trash)
                                                    .disabled(!enabled)
                                                    .on_click(move |_, window, cx| {
                                                        let view = view.clone();
                                                        let path = Arc::clone(&path);
                                                        window.defer(cx, move |window, cx| {
                                                            let _ = view.update(cx, |this, cx| {
                                                                this.delete_old_sessions(
                                                                    path.as_ref(),
                                                                    days,
                                                                    window,
                                                                    cx,
                                                                );
                                                            });
                                                        });
                                                    }),
                                                );
                                            }
                                            let view = view.clone();
                                            let delete_path = Arc::clone(&delete_path);
                                            let delete_anchor = delete_anchor.clone();
                                            menu.item(PopupMenuItem::separator()).item(
                                                PopupMenuItem::new(text::delete_project_sessions())
                                                    .icon(IconName::Trash)
                                                    .disabled(!delete_enabled)
                                                    .on_click(move |_, _, cx| {
                                                        let _ = view.update(cx, |this, cx| {
                                                            let ids = this.session_ids(Some(
                                                                delete_path.as_ref(),
                                                            ));
                                                            this.prepare_session_deletion(
                                                                ids,
                                                                delete_anchor.clone(),
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            )
                                        }
                                    },
                                ))
                                .when_some(
                                    self.owner.render_session_delete_popup(&delete_anchor, p, cx),
                                    |button, popup| button.child(popup),
                                ),
                        )
                    }),
            )
            .when(expanded, |project| {
                project.child(
                    div()
                        .children(sessions.iter().take(visible_count).map(|row| {
                            SessionRowView::new(self.sidebar, self.owner)
                                .render_session_row(row, expanded, p, cx)
                        }))
                        .when(count > SESSION_LIMIT, |body| {
                            body.child(
                                Button::new(SharedString::from(format!(
                                    "more-sessions:{}",
                                    cwd.display()
                                )))
                                .ghost()
                                .small()
                                .w_full()
                                .text_color(p.muted())
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .pl(rems(1.125))
                                        .w_full()
                                        .min_w_0()
                                        .child(div().flex_shrink_0().child(if sessions_expanded {
                                            text::show_less()
                                        } else {
                                            text::show_more()
                                        })),
                                )
                                .accessibility_label(if sessions_expanded {
                                    text::fewer_sessions(cwd.display())
                                } else {
                                    text::more_sessions(cwd.display())
                                })
                                .disabled(!expanded)
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.with_sidebar(|sidebar| {
                                            sidebar.toggle_sessions(path.as_ref());
                                        });
                                        cx.notify();
                                    },
                                )),
                            )
                        }),
                )
            })
            .into_any_element()
    }
}
