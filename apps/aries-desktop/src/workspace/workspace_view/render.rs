use gpui_kit::component::menu::DropdownMenu;
use gpui_kit::component::window_corner_radii;

use crate::i18n::conversation as chat_text;
use crate::workspace::settings::ChatWidth;
use crate::workspace::workspace_view::surface::{
    SURFACE_GAP, SURFACE_HALF_GAP, TITLE_BAR_HEIGHT, sidebar_width_range, surface,
    surface_resize_handle, workspace_size,
};
use crate::workspace::workspace_view::*;

impl Render for WorkspaceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::new(cx.theme().mode);
        let font_size = cx.theme().font_size;
        let workspace = workspace_size(window);
        let window_radii = window_corner_radii(window, cx);
        let sidebar_range = sidebar_width_range(workspace.width, font_size);
        let sidebar_available = sidebar_range.as_ref().map(|range| range.end);
        let visible_sidebar = sidebar_range.filter(|_| self.sidebar_visible);
        let sidebar_visible = visible_sidebar.is_some();
        if !sidebar_visible && self.sidebar_focus_handle.contains_focused(window, cx) {
            cx.defer_in(window, |this, window, cx| {
                if this.sidebar_focus_handle.contains_focused(window, cx) {
                    this.sidebar_toggle_focus_handle.focus(window, cx);
                }
            });
        }
        let sidebar_default = font_size * 16.25;
        let sidebar_width = visible_sidebar.as_ref().map_or(Pixels::ZERO, |range| {
            self.layout
                .read(cx)
                .sizes()
                .first()
                .copied()
                .unwrap_or(sidebar_default)
                .clamp(range.start, range.end)
        });
        let body_size = size(
            (workspace.width - SURFACE_GAP * 2.).max(Pixels::ZERO),
            (workspace.height - TITLE_BAR_HEIGHT.to_pixels(window.rem_size()) - SURFACE_GAP * 2.)
                .max(Pixels::ZERO),
        );
        let main_width = if sidebar_visible {
            body_size.width - sidebar_width - SURFACE_HALF_GAP
        } else {
            body_size.width
        };
        let main = self.render_terminal_layout(p, size(main_width, body_size.height), cx);
        let body = if let Some(range) = visible_sidebar {
            let panel_style = div().size_full().style().clone();
            h_resizable("layout")
                .with_state(&self.layout)
                .with_handle_appearance(surface_resize_handle())
                .child(
                    resizable_panel()
                        .size(sidebar_default)
                        .size_range(range)
                        .pr(SURFACE_HALF_GAP)
                        .child(
                            surface(p, p.sidebar())
                                .track_focus(&self.sidebar_focus_handle)
                                .child(self.render_sidebar(panel_style, window, cx)),
                        ),
                )
                .child(resizable_panel().pl(SURFACE_HALF_GAP).child(main))
                .into_any_element()
        } else {
            main
        };
        div()
            .size_full()
            .track_focus(&self.focus_handle)
            .child(tab_drag_lifecycle(self.tab_dragging.clone()))
            .capture_action(cx.listener(|this, _: &SaveFile, window, cx| {
                if let Some(id) = this.active_id() {
                    this.save_file_tab(id, window, cx);
                }
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                this.open_settings(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleTerminal, window, cx| {
                this.toggle_terminal(window, cx);
            }))
            .on_action(cx.listener(|this, _: &NewTerminal, window, cx| {
                this.new_terminal(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseTerminal, window, cx| {
                if this.terminal_visible
                    && let Some(id) = this.active_terminal
                {
                    this.close_terminal(id, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &PreviousTerminal, window, cx| {
                this.step_terminal(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NextTerminal, window, cx| {
                this.step_terminal(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, window, cx| {
                this.toggle_sidebar(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowSessionsSidebar, window, cx| {
                this.select_sidebar_pane(Pane::sessions(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowFilesSidebar, window, cx| {
                this.select_sidebar_pane(Pane::files(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowGitSidebar, window, cx| {
                this.select_sidebar_pane(Pane::git(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                if let Some(id) = this.active_id() {
                    this.execute_tab_command(TabCommand::close(id), window, cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &PreviousTab, window, cx| this.switch_tab(false, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &NextTab, window, cx| this.switch_tab(true, window, cx)),
            )
            .on_action(cx.listener(|this, _: &SplitTabRight, window, cx| {
                this.split_selected_tab(SplitSide::right(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &SplitTabDown, window, cx| {
                this.split_selected_tab(SplitSide::bottom(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &NewSession, window, cx| {
                this.new_session(window, cx);
            }))
            .flex()
            .flex_col()
            .rounded_tl(window_radii.top_left)
            .rounded_tr(window_radii.top_right)
            .rounded_bl(window_radii.bottom_left)
            .rounded_br(window_radii.bottom_right)
            .bg(p.chrome())
            .text_color(p.foreground())
            .font_family(cx.theme().font_family.clone())
            .text_sm()
            .child(
                TitleBar::new().h(TITLE_BAR_HEIGHT).bg(p.chrome().opacity(0.)).border_b_0().child(
                    div()
                        .flex()
                        .items_center()
                        .h_full()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .h_full()
                                .flex_shrink_0()
                                .px_2()
                                .gap_2()
                                .when(sidebar_visible, |group| {
                                    let inset = px(crate::startup::TITLEBAR_INSET);
                                    group.w(sidebar_width - inset).child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Aries"),
                                    )
                                })
                                .child(
                                    self.fps_counter
                                        .clone()
                                        .cached(div().w(rems(3.5)).h_full().style().clone()),
                                ),
                        )
                        .child(self.render_tab_bar(p, sidebar_available, cx))
                        .child(div().w_3().h_full().flex_shrink_0()),
                ),
            )
            .child(div().flex_1().min_w_0().min_h_0().p(SURFACE_GAP).child(body))
    }
}

impl WorkspaceView {
    pub fn render_content(
        &self,
        tab: Option<&WorkspaceTab>,
        p: Palette,
        style: StyleRefinement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(tab) = tab else {
            return self.render_empty_main(p, cx);
        };
        match tab {
            WorkspaceTab::Page(tab) => {
                let page = self.render_page(tab.page(), style);
                div().size_full().child(page).into_any_element()
            },
            WorkspaceTab::Diff(tab) => {
                if tab.view().read(cx).is_open() {
                    tab.view().clone().cached(style).into_any_element()
                } else if self.tab_groups.is_split() {
                    div().size_full().into_any_element()
                } else {
                    render_detail(tab.session().clone().cached(style)).into_any_element()
                }
            },
            WorkspaceTab::File(tab) => {
                render_detail(tab.view().clone().cached(style)).into_any_element()
            },
            WorkspaceTab::Session(tab) => div()
                .size_full()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id(("session-tools", tab.id()))
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .justify_end()
                        .pr_5()
                        .pt_1()
                        .child(self.render_chat_width_menu(tab.id())),
                )
                .child(div().flex_1().min_h_0().min_w_0().child(tab.view().clone().cached(style)))
                .into_any_element(),
        }
    }

    fn render_chat_width_menu(&self, tab_id: usize) -> impl IntoElement {
        let settings = self.settings.clone();
        Button::new(("chat-width", tab_id))
            .small()
            .ghost()
            .icon(IconName::Settings)
            .tooltip(chat_text::chat_width())
            .accessibility_label(chat_text::chat_width())
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                let current = settings.read(cx).preferences().chat_width();
                let mut menu = menu.label(chat_text::width());
                for (width, label) in ChatWidth::options() {
                    let settings = settings.clone();
                    menu = menu.item(PopupMenuItem::new(label).checked(width == current).on_click(
                        move |_, _, cx| {
                            settings.update(cx, |settings, cx| settings.set_chat_width(width, cx));
                        },
                    ));
                }
                menu
            })
    }

    fn render_page(&self, page: WorkspacePage, style: StyleRefinement) -> AnyElement {
        match page {
            WorkspacePage::Settings => self.settings.clone().cached(style).into_any_element(),
            WorkspacePage::Extensions => self.extensions.clone().cached(style).into_any_element(),
            WorkspacePage::Usage => self.usage.clone().cached(style).into_any_element(),
        }
    }

    pub fn observe_tab(
        view: &Entity<SessionView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.observe_in(view, window, |this, view, window, cx| {
            if view.update(cx, |view, _| view.take_new_tab_request()) {
                if this.selected_file_view().is_some() {
                    this.new_session(window, cx);
                } else {
                    this.active_view().unwrap_or(&this.sidebar).update(cx, |view, cx| {
                        view.new_chat(window, cx);
                    });
                }
            } else if let Some(session) = view.update(cx, |view, _| view.take_session_tab_request())
            {
                this.open_session(session, window, cx);
            } else {
                if view != this.sidebar {
                    let created = view.update(cx, |view, _| view.take_created_sidebar_session());
                    if let Some(session) = created {
                        this.sidebar.update(cx, |sidebar, cx| {
                            sidebar.receive_created_sidebar_session(session, cx);
                        });
                    }
                    if this.active_view() == Some(&view) {
                        this.sync_sidebar_active_session(cx);
                    } else {
                        this.sync_sidebar_session_states(cx);
                    }
                }
                cx.notify();
            }
        })
    }

    pub fn create_chat_view(
        cwd: impl Into<PathBuf>,
        agent: &AcpAgentConfig,
        backups_dir: impl Into<PathBuf>,
        mode: SessionRenderMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SessionView> {
        let host = cx.weak_entity();
        let view = cx.new(|cx| SessionView::new(cwd, backups_dir, agent.clone(), window, cx));
        view.update(cx, |view, _| {
            view.set_tab_host(host);
            view.set_render_mode(mode);
        });
        view
    }

    pub fn sync_sidebar_active_session(&mut self, cx: &mut Context<Self>) {
        let snapshot = self.active_view().map(|view| view.read(cx).sidebar_snapshot());
        self.sidebar.update(cx, |view, cx| view.sync_sidebar_active(snapshot, cx));
        self.sync_sidebar_session_states(cx);
        self.sync_file_directory(cx);
    }

    pub fn set_sidebar_session(&mut self, session_id: SessionId, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |view, cx| view.set_sidebar_session(session_id, cx));
        self.sync_file_directory(cx);
    }
}

fn tab_drag_lifecycle(dragging: Rc<Cell<bool>>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let released = dragging.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, _| {
                if phase == DispatchPhase::Capture && released.replace(false) {
                    window.refresh();
                }
            });
            let moved = dragging.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && moved.get() {
                    let viewport = Bounds::new(Point::default(), window.viewport_size());
                    if !viewport.contains(&event.position) {
                        moved.set(false);
                        cx.stop_active_drag(window);
                    }
                }
            });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && dragging.replace(false) {
                    cx.stop_active_drag(window);
                }
            });
        },
    )
    .absolute()
}

fn render_detail(element: impl IntoElement) -> Div {
    div().relative().size_full().min_w_0().min_h_0().child(element)
}

impl WorkspaceView {
    pub fn render_empty_main(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let project = self.cwd.file_name().unwrap_or(self.cwd.as_os_str()).to_string_lossy();
        div()
            .size_full()
            .min_h_0()
            .p_8()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .max_w(rems(22.5))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .text_center()
                    .child(Icon::new(IconName::MessageCircle).size_12().text_color(p.muted()))
                    .child(
                        div()
                            .mt_2()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.foreground())
                            .child(project.into_owned()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .line_height(rems(1.25))
                            .text_color(p.muted())
                            .child(text::empty_workspace()),
                    )
                    .child(
                        Button::new("empty-new-session")
                            .small()
                            .mt_4()
                            .icon(IconName::Plus)
                            .label(text::new_session())
                            .disabled(!self.sidebar.read(cx).can_start_new_chat())
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(NewSession), cx)
                            }),
                    )
                    .when(crate::keymap::HAS_EXTRA_BINDINGS, |empty| {
                        empty.child(
                            div()
                                .mt_2()
                                .text_xs()
                                .text_color(p.muted())
                                .child(text::workspace_shortcuts()),
                        )
                    }),
            )
            .into_any_element()
    }
}
