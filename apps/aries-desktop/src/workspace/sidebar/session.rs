use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Selectable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::workspace as text;
use crate::workspace::SessionView;
use crate::workspace::session::{ExecutionState, SessionOperation};
use crate::workspace::settings::palette::Palette;
use crate::workspace::sidebar::Sidebar;
use crate::workspace::sidebar::menu_trigger::sidebar_menu_trigger;
use crate::workspace::sidebar::motion::{SessionSurface, SidebarRow};

pub struct SessionRowView<'a> {
    sidebar: &'a Sidebar,
    owner: &'a SessionView,
}

impl<'a> SessionRowView<'a> {
    pub fn new(sidebar: &'a Sidebar, owner: &'a SessionView) -> Self {
        Self { sidebar, owner }
    }
    pub fn render_session_row(
        &self,
        row: &SidebarRow,
        expanded: bool,
        p: Palette,
        cx: &mut Context<SessionView>,
    ) -> AnyElement {
        let session = row.session();
        let enabled = expanded;
        let id = session.session_id.to_string();
        let execution = self.owner.execution();
        let current = execution.session_id() == Some(&session.session_id);
        let archived = session.archived.unwrap_or(false);
        let state = if self.owner.uses_sidebar_tab_host() {
            self.sidebar.session_state(&session.session_id)
        } else {
            self.owner
                .session_states()
                .find_map(|(id, state)| (id == &session.session_id).then_some(state))
        };
        let (status_label, status_indicator) = session_status(state, archived, p);
        let title = session
            .title
            .as_ref()
            .filter(|title| !title.trim().is_empty())
            .cloned()
            .or_else(|| {
                if !self.owner.uses_sidebar_tab_host() {
                    return None;
                }
                let host = self.owner.tab_host()?.upgrade()?;
                let source = host.read(cx).session_management_source(&session.session_id, cx)?;
                let execution = source.read(cx).execution();
                (execution.session_id() == Some(&session.session_id))
                    .then(|| execution.conversation().display_title())
            })
            .unwrap_or_else(|| {
                if current { execution.conversation().display_title() } else { id.clone() }
            });
        let display_title = crate::workspace::conversation::single_line(&title);
        let mut details = text::session_details(&title, status_label, session.cwd.display(), &id);
        if let Some(time) = &session.updated_at {
            details.push('\n');
            details.push_str(&text::updated_at(time));
        }
        let delete_id = session.session_id.clone();
        let action_label = text::more_session_actions(&title);
        let delete_anchor = format!("session:{delete_id}");
        let load_id = session.session_id.clone();
        let can_open_session = !archived
            && !self.owner.management().is_pending()
            && self.owner.execution().supports_load()
            && !self.owner.execution().is_disconnected()
            && (self.owner.tab_host().is_some() || self.owner.can_load_sessions());
        let capabilities = self.owner.session_management_capabilities(&session.session_id, cx);
        let has_actions = capabilities.title.is_some()
            || capabilities.fork.is_some()
            || capabilities.archive.is_some()
            || capabilities.delete.is_some();
        let view = cx.weak_entity();
        let selected = current
            && !self
                .owner
                .tab_host()
                .and_then(|host| host.upgrade())
                .is_some_and(|host| !host.read(cx).is_sessions_visible());
        SessionSurface::new(
            session.session_id.clone(),
            selected,
            cx.theme().sidebar_accent,
            div()
                .id(SharedString::from(format!("session:{id}")))
                .when(current, |row| row.anchor_scroll(Some(self.sidebar.anchor().clone())))
                .pl_3()
                .tooltip(move |window, cx| Tooltip::new(details.clone()).build(window, cx))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new(SharedString::from(format!("load-session:{id}")))
                                .custom(
                                    ButtonCustomVariant::new(cx).active(cx.theme().sidebar_accent),
                                )
                                .small()
                                .px_0()
                                .selected(selected)
                                .bg(cx.theme().transparent)
                                .flex_1()
                                .min_w_0()
                                .disabled(!enabled || !can_open_session)
                                .accessibility_label(text::open_session(title, status_label))
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(status_indicator)
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_left()
                                                .truncate()
                                                .font_weight(if selected {
                                                    FontWeight::MEDIUM
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .child(display_title),
                                        ),
                                )
                                .on_click(cx.listener(move |this, _, _window, cx| {
                                    let session = this
                                        .with_sidebar(|sidebar| {
                                            sidebar.motion().session(&load_id).cloned()
                                        });
                                    let Some(session) = session else { return };
                                    if this.tab_host().is_some() {
                                        this.request_session_tab(session, cx);
                                    } else {
                                        this.load_session(session, cx);
                                    }
                                })),
                        )
                        .child(
                            div()
                                .relative()
                                .flex_shrink_0()
                                .when(has_actions, |actions| actions.child(
                                    sidebar_menu_trigger(
                                        SharedString::from(format!("session-menu:{id}")),
                                        text::session_actions(),
                                        action_label,
                                        |button| button.text_color(p.muted())
                                            .disabled(!enabled || !self.owner.can_manage_sessions()),
                                        {
                                            let delete_anchor = delete_anchor.clone();
                                            let menu_id = session.session_id.clone();
                                            move |mut menu, _, cx| {
                                                let Some(owner) = view.upgrade() else { return menu; };
                                                let owner = owner.read(cx);
                                                let caps = owner.session_management_capabilities(&menu_id, cx);
                                                let available = enabled && owner.management_available(&menu_id, cx);
                                                for (label, operation, supported) in [
                                                    (text::rename(), SessionOperation::title(), caps.title.is_some()),
                                                    (text::duplicate_session(), SessionOperation::fork(), caps.fork.is_some()),
                                                    (if archived { text::restore_session() } else { text::archive_session() }, SessionOperation::archive(!archived), caps.archive.is_some()),
                                                ] {
                                                    if !supported { continue; }
                                                    let view = view.clone();
                                                    let id = menu_id.clone();
                                                    menu = menu.item(PopupMenuItem::new(label).disabled(!available).on_click(move |_, window, cx| {
                                                        let view = view.clone(); let id = id.clone();
                                                        window.defer(cx, move |window, cx| {
                                                            let _ = view.update(cx, |this, cx| {
                                                                let session = this.with_sidebar(|sidebar| sidebar.motion().session(&id).cloned());
                                                                let Some(session) = session else { return };
                                                                match operation {
                                                                    SessionOperation::Title => this.rename_session(session, window, cx),
                                                                    SessionOperation::Fork => this.fork_session(session, cx),
                                                                    SessionOperation::Archive(_) => this.archive_session(session, cx),
                                                                }
                                                            });
                                                        });
                                                    }));
                                                }
                                                if owner.supports_session_deletion() {
                                                    if caps.title.is_some() || caps.fork.is_some() || caps.archive.is_some() {
                                                        menu = menu.separator();
                                                    }
                                                    let view = view.clone();
                                                    let delete_id = delete_id.clone();
                                                    let delete_anchor = delete_anchor.clone();
                                                    menu = menu.item(PopupMenuItem::new(text::delete_session()).icon(IconName::Trash).disabled(!available).on_click(move |_, _, cx| {
                                                        let _ = view.update(cx, |this, cx| this.prepare_session_deletion(vec![delete_id.clone()], delete_anchor.clone(), cx));
                                                    }));
                                                }
                                                menu
                                            }
                                        },
                                    ),
                                ))
                                .when_some(
                                    enabled
                                        .then(|| {
                                            self.owner.render_session_delete_popup(
                                                &delete_anchor,
                                                p,
                                                cx,
                                            )
                                        })
                                        .flatten(),
                                    |button, popup| button.child(popup),
                                ),
                        ),
                )
                .into_any_element(),
        )
        .into_any_element()
    }
}

fn session_status(
    state: Option<ExecutionState>,
    archived: bool,
    p: Palette,
) -> (&'static str, AnyElement) {
    let (label, name) = if archived {
        (text::archived(), IconName::Archive)
    } else if let Some(state) = state {
        return (state.label(), state.render_indicator(p));
    } else {
        (text::historical_session(), IconName::FileText)
    };
    (
        label,
        div()
            .size_4()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(Icon::new(name).size_3().text_color(p.muted()))
            .into_any_element(),
    )
}
