use crate::workspace::workspace_view::*;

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

    pub fn selected_file_directory(&self, cx: &App) -> Option<PathBuf> {
        if let Some(target) = self.selected_file_view().and_then(|view| view.read(cx).target()) {
            return Some(target.directory().to_owned());
        }
        let execution = self.selected_session_view()?.read(cx).execution();
        (execution.active_session_id().is_some() || execution.directory_selected())
            .then(|| execution.tab_directory().to_owned())
            .filter(|directory| !directory.as_os_str().is_empty())
    }

    pub fn sync_file_directory(&mut self, cx: &mut Context<Self>) {
        let Some(directory) = self.selected_file_directory(cx) else {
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
            tree.track_current_file(current, cx);
        });
    }

    pub fn active_terminal_view(&self) -> Option<&Entity<TerminalView>> {
        self.terminals.get(self.active_terminal)
    }

    fn sync_terminal_visibility(&self, cx: &mut Context<Self>) {
        for (index, terminal) in self.terminals.iter().enumerate() {
            let visible = self.terminal_visible && index == self.active_terminal;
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

    fn push_terminal(&mut self, directory: PathBuf, cx: &mut Context<Self>) {
        let terminal = cx.new(|cx| TerminalView::new(directory, cx));
        self.terminals.push(terminal);
        self.active_terminal = self.terminals.len() - 1;
    }

    pub fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terminal_visible {
            self.terminal_visible = false;
            self.terminal_zoomed = false;
            self.sync_terminal_visibility(cx);
            let focus =
                self.terminal_previous_focus.take().unwrap_or_else(|| self.focus_handle.clone());
            window.focus(&focus, cx);
        } else {
            self.terminal_previous_focus = window.focused(cx);
            if self.terminals.is_empty() {
                let directory = self.current_directory(cx);
                self.push_terminal(directory, cx);
            }
            self.terminal_visible = true;
            self.sync_terminal_visibility(cx);
            self.focus_active_terminal(window, cx);
        }
        cx.notify();
    }

    pub fn new_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let directory = self.current_directory(cx);
        if !self.terminal_visible {
            self.terminal_previous_focus = window.focused(cx);
        }
        self.push_terminal(directory, cx);
        self.terminal_visible = true;
        self.sync_terminal_visibility(cx);
        self.focus_active_terminal(window, cx);
        cx.notify();
    }

    pub fn select_terminal(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.terminals.len() {
            return;
        }
        self.active_terminal = index;
        self.sync_terminal_visibility(cx);
        self.focus_active_terminal(window, cx);
        cx.notify();
    }

    pub fn step_terminal(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.terminals.len();
        if count < 2 {
            return;
        }
        let index = if forward {
            (self.active_terminal + 1) % count
        } else {
            (self.active_terminal + count - 1) % count
        };
        self.select_terminal(index, window, cx);
    }

    pub fn close_terminal(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.terminals.len() {
            return;
        }
        let terminal = self.terminals.remove(index);
        terminal.update(cx, |terminal, cx| terminal.close(cx));
        if self.terminals.is_empty() {
            self.active_terminal = 0;
            self.terminal_visible = false;
            self.terminal_zoomed = false;
            self.sync_terminal_visibility(cx);
            let focus =
                self.terminal_previous_focus.take().unwrap_or_else(|| self.focus_handle.clone());
            window.focus(&focus, cx);
        } else {
            if self.active_terminal > index {
                self.active_terminal -= 1;
            }
            self.active_terminal = self.active_terminal.min(self.terminals.len() - 1);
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
        content: AnyElement,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(terminal) = self.terminal_visible.then(|| self.active_terminal_view()).flatten()
        else {
            return content;
        };
        let terminal = self.render_terminal(terminal, cx).into_any_element();
        if self.terminal_zoomed {
            return terminal;
        }
        let font_size = cx.theme().font_size;
        let height = (window.viewport_size().height - font_size * 2.625).max(font_size);
        let content_minimum = (font_size * 12.).min(height * 0.6);
        let terminal_minimum = (font_size * 8.).min(height * 0.4);
        let terminal_maximum = height - content_minimum;
        let terminal_height = (height / 3.).clamp(terminal_minimum, terminal_maximum);
        v_resizable("main-terminal-layout")
            .with_state(&self.terminal_layout)
            .child(
                resizable_panel()
                    .size(height - terminal_height)
                    .size_range(content_minimum..Pixels::MAX)
                    .child(content),
            )
            .child(
                resizable_panel()
                    .size(terminal_height)
                    .size_range(terminal_minimum..terminal_maximum)
                    .child(terminal),
            )
            .into_any_element()
    }

    pub fn render_terminal(
        &self,
        terminal: &Entity<TerminalView>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id("terminal-panel")
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                GlobalState::suppress_text_selection(cx);
            })
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .overflow_hidden()
            .child(self.render_terminal_header(cx))
            .child(div().flex_1().min_h_0().min_w_0().p_2().child(terminal.clone()))
    }

    fn render_terminal_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let tabs: Vec<_> =
            (0..self.terminals.len()).map(|index| self.render_terminal_tab(index, cx)).collect();
        let zoom_label = if self.terminal_zoomed { "还原" } else { "满屏" };
        let tab_bar = cx.theme().tab_bar;
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .h_9()
            .gap_1()
            .px_2()
            .border_b_1()
            .border_color(border)
            .bg(tab_bar)
            .child(div().flex_shrink_0().px_1().text_color(muted).child("终端"))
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
                    .accessibility_label("新建终端")
                    .tooltip_with_action("新建终端", &NewTerminal, None)
                    .on_click(cx.listener(|this, _, window, cx| this.new_terminal(window, cx))),
            )
            .child(
                Button::new("zoom-terminal")
                    .small()
                    .ghost()
                    .label(zoom_label)
                    .accessibility_label(if self.terminal_zoomed {
                        "还原终端面板"
                    } else {
                        "终端铺满工作区"
                    })
                    .on_click(
                        cx.listener(|this, _, window, cx| this.toggle_terminal_zoom(window, cx)),
                    ),
            )
            .child(
                Button::new("hide-terminal")
                    .small()
                    .ghost()
                    .label("隐藏")
                    .tooltip_with_action("隐藏终端", &ToggleTerminal, None)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_terminal(window, cx))),
            )
            .into_any_element()
    }

    fn render_terminal_tab(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(terminal) = self.terminals.get(index) else {
            return div().into_any_element();
        };
        let active = index == self.active_terminal;
        let title = self.terminal_title(index, cx);
        let directory = terminal.read(cx).directory().display().to_string();
        let radius = cx.theme().radius_tokens().md;
        let active_foreground = cx.theme().tab_active_foreground;
        let foreground = cx.theme().tab_foreground;
        let active_background = cx.theme().tab_active;
        let background = cx.theme().tab;
        let hover = cx.theme().accent;
        let transparent = cx.theme().transparent;
        let muted = cx.theme().muted_foreground;
        let tab_label = format!("切换到终端 {title} · {directory}");
        let close_label = format!("关闭终端 {title}");
        div()
            .id(("terminal-tab", index))
            .h_7()
            .w(rems(11.25))
            .min_w(rems(11.25))
            .flex_shrink_0()
            .pr_0p5()
            .gap_1()
            .flex()
            .items_center()
            .rounded(radius)
            .bg(if active { active_background } else { background })
            .when(!active, |tab| tab.hover(|style| style.bg(hover)))
            .child(
                Button::new(("terminal-tab-button", index))
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .foreground(if active { active_foreground } else { foreground })
                            .hover(transparent),
                    )
                    .small()
                    .h_full()
                    .px_0()
                    .rounded(radius)
                    .flex_1()
                    .min_w_0()
                    .accessibility_label(tab_label)
                    .tooltip(directory)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select_terminal(index, window, cx);
                    }))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .line_clamp(1)
                            .px_2()
                            .text_left()
                            .text_sm()
                            .text_color(if active { active_foreground } else { foreground })
                            .child(title),
                    ),
            )
            .child(
                Button::new(("close-terminal", index))
                    .icon(Icon::new(IconName::X).size(rems(0.6875)))
                    .ghost()
                    .xsmall()
                    .flex_shrink_0()
                    .text_color(muted)
                    .tooltip_with_action("关闭终端", &CloseTerminal, None)
                    .accessibility_label(close_label)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.close_terminal(index, window, cx);
                    })),
            )
            .into_any_element()
    }

    fn terminal_title(&self, index: usize, cx: &App) -> SharedString {
        let Some(terminal) = self.terminals.get(index) else {
            return SharedString::default();
        };
        let directory = terminal.read(cx).directory();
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
            .take(index + 1)
            .filter(|view| view.read(cx).directory() == directory)
            .count();
        format!("{name} {ordinal}").into()
    }
}
