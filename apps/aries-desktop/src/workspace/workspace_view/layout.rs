use gpui_kit::component::notification::Notification;

use crate::i18n::tools::terminal_unsupported;
use crate::workspace::workspace_view::closable_tab::ClosableTab;
use crate::workspace::workspace_view::surface::{SURFACE_HALF_GAP, surface, surface_resize_handle};
use crate::workspace::workspace_view::*;

fn terminal_index(mut ids: impl Iterator<Item = EntityId>, id: EntityId) -> Option<usize> {
    ids.position(|candidate| candidate == id)
}

fn terminal_after_close<T>(terminals: &[T], closed_ix: usize) -> Option<&T> {
    terminals.get(closed_ix).or_else(|| terminals.last())
}

impl WorkspaceView {
    pub fn show_diff(
        &mut self,
        session: &WeakEntity<SessionView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = session.upgrade() else {
            return;
        };
        let diff = session.read(cx).git_panel().diff().clone();
        if !diff.read(cx).is_open() {
            return;
        }
        let existing = self
            .tabs
            .iter()
            .position(|tab| tab.diff().is_some_and(|view| view.entity_id() == diff.entity_id()));
        let index = if let Some(index) = existing {
            index
        } else {
            let id = self.next_id;
            self.next_id += 1;
            let subscription = Self::observe_diff(id, &diff, window, cx);
            let source = self.tabs.iter().position(|tab| {
                tab.session().is_some_and(|view| view.entity_id() == session.entity_id())
            });
            let tab =
                WorkspaceTab::new_diff(DiffTab::new(Tab::new(id, diff, subscription), session));
            if let Some(source) = source {
                let insert = source + 1;
                self.insert_tab(insert, tab);
                insert
            } else {
                self.push_tab(tab)
            }
        };
        self.invalidate_file_navigation(cx);
        self.select_tab(index, window, cx);
        cx.notify();
    }

    pub fn observe_diff(
        id: usize,
        view: &Entity<GitDiffView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe_in(view, window, move |_, view, _: &DiffTargetChanged, window, cx| {
            if view.read(cx).is_open() {
                cx.notify();
                return;
            }
            cx.defer_in(window, move |this, _, cx| {
                if this.tabs.iter().any(|tab| tab.id() == id && !tab.is_pending(cx)) {
                    this.close_tab(id, cx);
                }
            });
        })
    }

    pub fn selected_file_directory<'a>(&'a self, cx: &'a App) -> Option<&'a Path> {
        if let Some(target) = self.selected_file_view().and_then(|view| view.read(cx).target()) {
            return Some(target.directory());
        }
        let execution = self.selected_session_view()?.read(cx).execution();
        (execution.active_session_id().is_some() || execution.directory_selected())
            .then(|| execution.tab_directory())
            .filter(|directory| !directory.as_os_str().is_empty())
    }

    pub fn sync_file_directory(&mut self, cx: &mut Context<Self>) {
        let Some(directory) = self.selected_file_directory(cx).map(ToOwned::to_owned) else {
            self.file_tree.update(cx, |tree, cx| tree.track_current_file(None, cx));
            if self.sidebar_pane == Pane::files() {
                self.sidebar_pane = Pane::sessions();
                let owner = cx.weak_entity();
                let window = self.window;
                cx.defer(move |cx| {
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            if this.selected_file_directory(cx).is_none()
                                && this.sidebar_visible
                                && this.sidebar_focus_handle.contains_focused(window, cx)
                            {
                                this.sidebar_sessions_focus_handle.focus(window, cx);
                            }
                        });
                    });
                });
                cx.notify();
            }
            return;
        };
        let current = self
            .active_file_view()
            .and_then(|view| view.read(cx).target())
            .map(|target| target.path().to_owned());
        self.file_tree.update(cx, |tree, cx| {
            tree.set_directory(directory, cx);
            tree.track_current_file(current.as_deref(), cx);
        });
    }

    fn terminal_index(&self, id: EntityId) -> Option<usize> {
        terminal_index(self.terminals.iter().map(Entity::entity_id), id)
    }

    pub fn active_terminal_view(&self) -> Option<&Entity<TerminalView>> {
        self.terminal_index(self.active_terminal?).map(|ix| &self.terminals[ix])
    }

    fn sync_terminal_visibility(&self, cx: &mut Context<Self>) {
        for terminal in &self.terminals {
            let visible =
                self.terminal_visible && self.active_terminal == Some(terminal.entity_id());
            terminal.update(cx, |terminal, cx| terminal.set_visible(visible, cx));
        }
    }

    fn focus_active_terminal(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(terminal) = self.active_terminal_view() else {
            return;
        };
        let focus_handle = terminal.read(cx).focus_handle(cx);
        window.focus(&focus_handle, cx);
        window.notify_text_input_changed(&focus_handle);
    }

    pub fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal_visible {
            self.terminal_visible = false;
            self.terminal_zoomed = false;
            self.sync_terminal_visibility(cx);
            let focus =
                self.terminal_previous_focus.take().unwrap_or_else(|| self.focus_handle.clone());
            window.focus(&focus, cx);
        } else if self.terminals.is_empty() {
            self.new_terminal(window, cx);
            return;
        } else {
            self.terminal_previous_focus = window.focused(cx);
            self.terminal_visible = true;
            self.sync_terminal_visibility(cx);
            self.focus_active_terminal(window, cx);
        }
        cx.notify();
    }

    pub fn new_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(terminal) = TerminalView::open(self.current_directory(cx), cx) else {
            window.push_notification(
                Notification::info(terminal_unsupported()).id::<NewTerminal>(),
                cx,
            );
            return;
        };
        if !self.terminal_visible {
            self.terminal_previous_focus = window.focused(cx);
        }
        self.active_terminal = Some(terminal.entity_id());
        self.terminals.push(terminal);
        self.terminal_visible = true;
        self.sync_terminal_visibility(cx);
        self.focus_active_terminal(window, cx);
        cx.notify();
    }

    fn select_terminal(&mut self, id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal_index(id).is_none() {
            return;
        }
        self.active_terminal = Some(id);
        self.sync_terminal_visibility(cx);
        self.focus_active_terminal(window, cx);
        cx.notify();
    }

    pub fn step_terminal(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.terminals.len();
        if count < 2 {
            return;
        }
        let Some(active_ix) = self.active_terminal.and_then(|id| self.terminal_index(id)) else {
            return;
        };
        let index = if forward { (active_ix + 1) % count } else { (active_ix + count - 1) % count };
        self.select_terminal(self.terminals[index].entity_id(), window, cx);
    }

    pub fn close_terminal(&mut self, id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.terminal_index(id) else {
            return;
        };
        let terminal = self.terminals.remove(index);
        terminal.update(cx, |terminal, cx| terminal.close(cx));
        if self.active_terminal == Some(id) {
            self.active_terminal =
                terminal_after_close(&self.terminals, index).map(Entity::entity_id);
        }
        if self.terminals.is_empty() {
            self.terminal_visible = false;
            self.terminal_zoomed = false;
            self.sync_terminal_visibility(cx);
            let focus =
                self.terminal_previous_focus.take().unwrap_or_else(|| self.focus_handle.clone());
            window.focus(&focus, cx);
        } else {
            self.sync_terminal_visibility(cx);
            self.focus_active_terminal(window, cx);
        }
        cx.notify();
    }

    pub fn toggle_terminal_zoom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal_zoomed = !self.terminal_zoomed;
        self.focus_active_terminal(window, cx);
        cx.notify();
    }

    pub fn render_terminal_layout(
        &self,
        p: Palette,
        available: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(terminal) = self.terminal_visible.then(|| self.active_terminal_view()).flatten()
        else {
            let content =
                surface(p, p.background()).child(self.render_tab_groups(p, available, cx));
            return content.into_any_element();
        };
        let terminal = self.render_terminal(terminal, p, cx).into_any_element();
        if self.terminal_zoomed {
            return terminal;
        }
        let font_size = cx.theme().font_size;
        let height = available.height.max(Pixels::ZERO);
        let content_minimum = (font_size * 12. + SURFACE_HALF_GAP).min(height * 0.6);
        let terminal_maximum = height - content_minimum;
        let terminal_minimum = (font_size * 8. + SURFACE_HALF_GAP).min(terminal_maximum);
        let terminal_height = (height / 3.).clamp(terminal_minimum, terminal_maximum);
        let current_terminal_height = self
            .terminal_layout
            .read(cx)
            .sizes()
            .get(1)
            .copied()
            .unwrap_or(terminal_height)
            .clamp(terminal_minimum, terminal_maximum);
        let content_height =
            (height - current_terminal_height - SURFACE_HALF_GAP).max(Pixels::ZERO);
        let content = surface(p, p.background()).child(self.render_tab_groups(
            p,
            size(available.width, content_height),
            cx,
        ));
        v_resizable("main-terminal-layout")
            .with_state(&self.terminal_layout)
            .with_handle_appearance(surface_resize_handle())
            .child(
                resizable_panel()
                    .size(height - terminal_height)
                    .size_range(content_minimum..Pixels::MAX)
                    .pb(SURFACE_HALF_GAP)
                    .child(content),
            )
            .child(
                resizable_panel()
                    .size(terminal_height)
                    .size_range(terminal_minimum..terminal_maximum)
                    .pt(SURFACE_HALF_GAP)
                    .child(terminal),
            )
            .into_any_element()
    }

    fn render_terminal(
        &self,
        terminal: &Entity<TerminalView>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        surface(p, p.sidebar())
            .id("terminal-panel")
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                GlobalState::suppress_text_selection(cx);
            })
            .flex()
            .flex_col()
            .child(self.render_terminal_header(p, cx))
            .child(
                div().flex_1().min_h_0().min_w_0().overflow_hidden().p_1().child(terminal.clone()),
            )
    }

    fn render_terminal_header(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let tabs: Vec<_> = self
            .terminals
            .iter()
            .enumerate()
            .map(|(ix, terminal)| self.render_terminal_tab(terminal, ix, cx))
            .collect();
        let zoom_label = if self.terminal_zoomed { text::restore() } else { text::maximize() };
        let border = cx.theme().sidebar_border;
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .h_9()
            .gap_1()
            .px_2()
            .border_b_1()
            .border_color(border)
            .child(div().flex_shrink_0().px_1().text_color(p.muted()).child(text::terminal()))
            .child(
                div()
                    .id("terminal-tab-scroll")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap_1()
                    .overflow_x_scroll()
                    .track_scroll(&self.terminal_tab_scroll)
                    .children(tabs),
            )
            .child(
                Button::new("new-terminal")
                    .xsmall()
                    .ghost()
                    .icon(Icon::new(IconName::Plus))
                    .accessibility_label(text::new_terminal())
                    .tooltip_with_action(text::new_terminal(), &NewTerminal, None)
                    .on_click(cx.listener(|this, _, window, cx| this.new_terminal(window, cx))),
            )
            .child(
                Button::new("zoom-terminal")
                    .small()
                    .ghost()
                    .label(zoom_label)
                    .accessibility_label(if self.terminal_zoomed {
                        text::restore_terminal()
                    } else {
                        text::maximize_terminal()
                    })
                    .on_click(
                        cx.listener(|this, _, window, cx| this.toggle_terminal_zoom(window, cx)),
                    ),
            )
            .child(
                Button::new("hide-terminal")
                    .small()
                    .ghost()
                    .label(text::hide())
                    .tooltip_with_action(text::hide_terminal(), &ToggleTerminal, None)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_terminal(window, cx))),
            )
            .into_any_element()
    }

    fn render_terminal_tab(
        &self,
        terminal: &Entity<TerminalView>,
        ix: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = terminal.entity_id();
        let directory = terminal.read(cx).directory();
        let title = self.terminal_title(directory, ix, cx);
        let directory = directory.display().to_string();
        let tab_label = text::switch_terminal(&title, &directory);
        let close_label = text::close_terminal_named(&title);
        ClosableTab::terminal(id, self.active_terminal == Some(id), cx)
            .render(
                |button, label| {
                    button
                        .accessibility_label(tab_label)
                        .tooltip(directory)
                        .child(label.child(title))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select_terminal(id, window, cx);
                        }))
                },
                |button| {
                    button
                        .tooltip_with_action(text::close_terminal(), &CloseTerminal, None)
                        .accessibility_label(close_label)
                },
                cx.listener(move |this, _, window, cx| this.close_terminal(id, window, cx)),
            )
            .into_any_element()
    }

    fn terminal_title(&self, directory: impl AsRef<Path>, ix: usize, cx: &App) -> SharedString {
        let directory = directory.as_ref();
        let name = directory
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| directory.display().to_string());
        let duplicates =
            self.terminals.iter().filter(|view| view.read(cx).directory() == directory).count();
        if duplicates < 2 {
            return name.into();
        }
        let ordinal = self
            .terminals
            .iter()
            .take(ix + 1)
            .filter(|view| view.read(cx).directory() == directory)
            .count();
        format!("{name} {ordinal}").into()
    }
}
