use crate::workspace::workspace_view::closable_tab::ClosableTab;
use crate::workspace::workspace_view::*;

fn collect_title_groups<'a>(node: &'a TabNode, groups: &mut Vec<&'a TabGroup>) {
    match node {
        TabNode::Group(group) => groups.push(group),
        TabNode::Split(split) => {
            collect_title_groups(split.first(), groups);
            if split.axis() == Axis::Horizontal {
                collect_title_groups(split.second(), groups);
            }
        },
    }
}

impl WorkspaceView {
    pub fn render_tab_bar(
        &self,
        p: Palette,
        sidebar_available: Option<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sidebar_visible = self.sidebar_visible && sidebar_available.is_some();
        let label = if sidebar_visible { text::collapse_sidebar() } else { text::expand_sidebar() };
        let icon = if sidebar_visible { IconName::PanelLeftClose } else { IconName::PanelLeftOpen };
        let shortcut = if cfg!(target_os = "macos") { "⌘B" } else { "Ctrl+B" };
        div()
            .id("tab-bar")
            .h_9()
            .flex_shrink_0()
            .px_2()
            .gap_1()
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .child(
                Button::new("toggle-sidebar")
                    .track_focus(&self.sidebar_toggle_focus_handle)
                    .ghost()
                    .small()
                    .icon(Icon::new(icon))
                    .accessibility_label(label)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .disabled(sidebar_available.is_none())
                    .tooltip(if sidebar_available.is_some() {
                        format!("{label} {shortcut}")
                    } else {
                        text::sidebar_too_narrow().into()
                    })
                    .on_click(|_, window, cx| {
                        cx.stop_propagation();
                        window.dispatch_action(Box::new(ToggleSidebar), cx);
                    }),
            )
            .child(self.render_title_tabs(p, cx))
            .into_any_element()
    }

    fn render_title_tabs(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut groups = Vec::new();
        collect_title_groups(self.tab_groups.root(), &mut groups);
        if let [group] = groups.as_slice() {
            return self.render_tab_strip(group, p, cx);
        }
        let border = cx.theme().border;
        let strips: Vec<_> = groups
            .into_iter()
            .enumerate()
            .map(|(index, group)| {
                let is_active = self.tab_groups.active().id() == group.id();
                let strip = div()
                    .flex()
                    .min_w_0()
                    .overflow_hidden()
                    .when(index > 0, |strip| strip.border_l_1().border_color(border).pl_2())
                    .when(is_active, |strip| strip.bg(cx.theme().tab_bar))
                    .child(self.render_tab_strip(group, p, cx));
                (group.bounds_handle(), strip)
            })
            .collect();
        let terminal_zoomed = self.terminal_zoomed;
        let layout = canvas(
            move |bounds, window, cx| {
                let mut left = bounds.left();
                let count = strips.len();
                let equal_width = bounds.size.width / count as f32;
                let minimum = (window.rem_size() * 3.).min(equal_width);
                let right = bounds.right();
                strips
                    .into_iter()
                    .enumerate()
                    .map(|(index, (pane_bounds, strip))| {
                        let remaining = count - index - 1;
                        let pane = pane_bounds.get();
                        let end = if remaining == 0 {
                            right
                        } else if terminal_zoomed || pane.size.width <= Pixels::ZERO {
                            left + equal_width
                        } else {
                            pane.right().max(left + minimum).min(right - minimum * remaining as f32)
                        };
                        let width = (end - left).max(Pixels::ZERO);
                        let height = bounds.size.height;
                        let mut strip = strip.w(width).h(height).into_any_element();
                        strip.prepaint_as_root(
                            point(left, bounds.top()),
                            size(width.into(), height.into()),
                            window,
                            cx,
                        );
                        left = end;
                        strip
                    })
                    .collect::<Vec<_>>()
            },
            |_, mut strips, window, cx| {
                for strip in &mut strips {
                    strip.paint(window, cx);
                }
            },
        )
        .absolute()
        .inset_0();
        div().relative().h_full().flex_1().min_w_0().child(deferred(layout)).into_any_element()
    }

    pub fn render_tab_strip(
        &self,
        group: &TabGroup,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tab_width = if self.tab_groups.is_split() { rems(14.) } else { rems(19.) };
        let gap = rems(0.375);
        let tabs: Vec<_> = group
            .tabs()
            .iter()
            .filter_map(|id| {
                let tab = self.tab_index(*id).map(|ix| &self.tabs[ix])?;
                Some(self.render_tab(group, tab, tab_width, p, cx))
            })
            .collect();
        let target = group.id();
        let count = tabs.len();
        let scroll = group.scroll().clone();
        let strip = div()
            .id(("tab-scroll", target.as_usize()))
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(gap)
            .overflow_x_scroll()
            .track_scroll(group.scroll())
            .on_drop(cx.listener(move |this, drag: &DragTab, window, cx| {
                this.move_tab(drag, target, None, window, cx);
            }))
            .children(tabs);
        if count < 2 {
            return strip.into_any_element();
        }
        canvas(
            move |bounds, window, cx| {
                let tab_width = window.pixel_snap(tab_width.to_pixels(window.rem_size()));
                let gap = window.pixel_snap(gap.to_pixels(window.rem_size()));
                let content = tab_width * count as f32 + gap * (count - 1) as f32;
                let gutter = if content > bounds.size.width {
                    (window.rem_size() * 1.5).min(bounds.size.width / 4.)
                } else {
                    Pixels::ZERO
                };
                let width = bounds.size.width - gutter * 2.;
                let height = bounds.size.height;
                let mut strip = strip.w(width).h(height).into_any_element();
                strip.prepaint_as_root(
                    point(bounds.left() + gutter, bounds.top()),
                    size(width.into(), height.into()),
                    window,
                    cx,
                );
                let mut parts = vec![strip];
                let offset = -scroll.offset().x;
                for (visible, x, delta, id, label, icon) in [
                    (
                        offset > Pixels::ZERO,
                        bounds.left(),
                        width,
                        "scroll-tabs-left",
                        text::scroll_tabs_left(),
                        IconName::ChevronLeft,
                    ),
                    (
                        offset < scroll.max_offset().x,
                        bounds.right() - gutter,
                        -width,
                        "scroll-tabs-right",
                        text::scroll_tabs_right(),
                        IconName::ChevronRight,
                    ),
                ] {
                    if !visible || gutter == Pixels::ZERO {
                        continue;
                    }
                    let scroll = scroll.clone();
                    let button = Button::new((id, target.as_usize()))
                        .small()
                        .ghost()
                        .w(gutter)
                        .icon(icon)
                        .tooltip(label)
                        .accessibility_label(label)
                        .on_mouse_down(MouseButton::Left, |_, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                        })
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            let offset = scroll.offset();
                            let x = (offset.x + delta).clamp(-scroll.max_offset().x, Pixels::ZERO);
                            scroll.set_offset(point(x, offset.y));
                            window.refresh();
                        });
                    let mut slot = div()
                        .flex()
                        .items_center()
                        .w(gutter)
                        .h(height)
                        .child(button)
                        .into_any_element();
                    slot.prepaint_as_root(
                        point(x, bounds.top()),
                        size(gutter.into(), height.into()),
                        window,
                        cx,
                    );
                    parts.push(slot);
                }
                parts
            },
            |_, mut parts, window, cx| {
                for part in &mut parts {
                    part.paint(window, cx);
                }
            },
        )
        .flex_1()
        .min_w_0()
        .h_full()
        .into_any_element()
    }

    fn with_tab_interactions<E>(
        &self,
        tab: E,
        target: TabGroupId,
        id: usize,
        title: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement
    where
        E: StatefulInteractiveElement + ParentElement + Styled + IntoElement + 'static,
    {
        let owner = cx.weak_entity();
        let highlight_owner = owner.clone();
        let dragging = self.tab_dragging.clone();
        tab.on_drag(DragTab::new(owner.clone(), id, title), move |drag, _, _, cx| {
            dragging.set(true);
            cx.stop_propagation();
            cx.new(|_| drag.clone())
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .drag_over::<DragTab>(move |style, drag, _, cx| {
            if drag.owner == highlight_owner && drag.id != id {
                style.border_1().border_color(cx.theme().primary).bg(cx.theme().muted)
            } else {
                style
            }
        })
        .on_drop(cx.listener(move |this, drag: &DragTab, window, cx| {
            this.move_tab(drag, target, Some(id), window, cx);
        }))
        .context_menu(move |menu, _, cx| {
            let Some(view) = owner.upgrade() else {
                return menu;
            };
            view.read(cx).tab_menu(menu.scrollable(true), id, owner.clone(), cx)
        })
        .into_any_element()
    }

    pub fn tab_menu(
        &self,
        mut menu: PopupMenu,
        id: usize,
        owner: WeakEntity<Self>,
        cx: &App,
    ) -> PopupMenu {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id() == id) else {
            return menu;
        };
        if let Some(view) = tab.file() {
            let ready = view.read(cx).is_ready();
            let open = view.read(cx).is_open();
            let loading = view.read(cx).is_loading();
            let search =
                text::search_file(if cfg!(target_os = "macos") { "⌘F" } else { "Ctrl+F" });
            let copy = text::copy_contents(if cfg!(target_os = "macos") {
                "⌘⇧C"
            } else {
                "Ctrl+Shift+C"
            });
            for (label, command, disabled) in [
                (SharedString::from(search), FileTabCommand::search(), !ready),
                (copy.into(), FileTabCommand::copy_all(), !ready),
                (text::reload_file().into(), FileTabCommand::reload(), !open || loading),
                (text::copy_absolute_path().into(), FileTabCommand::copy_absolute_path(), !open),
                (text::copy_relative_path().into(), FileTabCommand::copy_relative_path(), !open),
                (text::locate_file().into(), FileTabCommand::locate(), !open),
            ] {
                let owner = owner.clone();
                menu = menu.item(PopupMenuItem::new(label).disabled(disabled).on_click(
                    move |_, window, cx| {
                        let owner = owner.clone();
                        window.defer(cx, move |window, cx| {
                            let _ = owner.update(cx, |this, cx| {
                                this.execute_file_tab_command(id, command, window, cx);
                            });
                        });
                    },
                ));
            }
            menu = menu.separator();
        }
        if let Some(group) = self.tab_groups.containing(id) {
            let target = group.id();
            for (label, side) in [
                (text::split_right(), SplitSide::right()),
                (text::split_down(), SplitSide::bottom()),
            ] {
                let owner = owner.clone();
                menu = menu.item(
                    PopupMenuItem::new(label)
                        .disabled(!self.can_split_tab(id, target, side, cx))
                        .on_click(move |_, window, cx| {
                            let owner = owner.clone();
                            window.defer(cx, move |window, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    this.split_tab(id, target, side, window, cx);
                                });
                            });
                        }),
                );
            }
            menu = menu.separator();
        }
        let closable = self
            .tab_groups
            .containing(id)
            .into_iter()
            .flat_map(TabGroup::tabs)
            .filter_map(|id| self.tab_index(*id).map(|ix| &self.tabs[ix]))
            .filter(|tab| !tab.is_pending(cx));
        let has_others = closable.clone().any(|tab| tab.id() != id);
        let has_closable = has_others || !tab.is_pending(cx);
        let (close_others, close_all) = if self.tab_groups.is_split() {
            (text::close_other_group_tabs(), text::close_all_group_tabs())
        } else {
            (text::close_other_tabs(), text::close_all_tabs())
        };
        for (label, command, disabled) in [
            (text::close(), TabCommand::close(id), tab.is_pending(cx)),
            (close_others, TabCommand::close_others(id), !has_others),
            (close_all, TabCommand::close_all(id), !has_closable),
        ] {
            let owner = owner.clone();
            menu = menu.item(PopupMenuItem::new(label).disabled(disabled).on_click(
                move |_, window, cx| {
                    window.defer(cx, {
                        let owner = owner.clone();
                        move |window, cx| {
                            let _ = owner.update(cx, |this, cx| {
                                this.execute_tab_command(command, window, cx)
                            });
                        }
                    });
                },
            ));
        }
        menu
    }

    pub fn execute_file_tab_command(
        &mut self,
        id: usize,
        command: FileTabCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.tab_index(id) else {
            return;
        };
        let Some(view) = self.tabs[index].file().cloned() else {
            return;
        };
        let Some(target) = view.read(cx).target().cloned() else {
            return;
        };
        match command {
            FileTabCommand::Search => {
                if !view.read(cx).is_ready() {
                    return;
                }
                self.select_tab(index, window, cx);
                if self.active_id() != Some(id) {
                    return;
                }
                let revision = self.file_navigation_revision;
                let owner = cx.weak_entity();
                window.on_next_frame(move |window, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        if this.is_sessions_visible()
                            && this.file_navigation_revision == revision
                            && this.active_id() == Some(id)
                            && let Some(view) = this
                                .tabs
                                .iter()
                                .find(|tab| tab.id() == id)
                                .and_then(WorkspaceTab::file)
                            && (this.focus_handle.is_focused(window)
                                || view.read(cx).focus_handle(cx).contains_focused(window, cx))
                        {
                            view.update(cx, |view, cx| view.search(window, cx));
                        }
                    });
                });
            },
            FileTabCommand::CopyAll => view.update(cx, |view, cx| view.copy_all(cx)),
            FileTabCommand::Reload => {
                if !view.read(cx).is_loading() {
                    self.request_file_operations(
                        VecDeque::from([PendingFileOperation::reload(id)]),
                        window,
                        cx,
                    );
                }
            },
            FileTabCommand::CopyAbsolutePath => {
                cx.write_to_clipboard(ClipboardItem::new_string(
                    target.path().to_string_lossy().into_owned(),
                ));
            },
            FileTabCommand::CopyRelativePath => {
                let path = self.normalize_file_path(target.path(), cx);
                let directory = self.normalize_file_path(target.directory(), cx);
                let relative = path.strip_prefix(directory).unwrap_or(&path);
                cx.write_to_clipboard(ClipboardItem::new_string(
                    relative.to_string_lossy().into_owned(),
                ));
            },
            FileTabCommand::Locate => {
                self.select_tab(index, window, cx);
                if self.active_id() != Some(id) {
                    return;
                }
                self.file_tree.update(cx, |tree, cx| tree.reveal(target.path(), cx));
                self.select_sidebar_pane(Pane::files(), window, cx);
            },
        }
    }

    pub fn file_tab_title(&self, id: usize, target: &OpenFile, cx: &App) -> String {
        let name = target.path().file_name().unwrap_or(target.path().as_os_str());
        let duplicate = self.tabs.iter().any(|tab| {
            tab.id() != id
                && tab
                    .file()
                    .and_then(|view| view.read(cx).target())
                    .is_some_and(|target| target.path().file_name() == Some(name))
        });
        if duplicate {
            let parent = target.path().parent().unwrap_or(target.path());
            let directory = self.normalize_file_path(target.directory(), cx);
            let parent = self.normalize_file_path(parent, cx);
            let relative = parent.strip_prefix(&directory).unwrap_or(&parent);
            let relative = relative.to_owned();
            let same_parent = self.tabs.iter().any(|tab| {
                tab.id() != id
                    && tab.file().and_then(|view| view.read(cx).target()).is_some_and(|other| {
                        other.path().file_name() == Some(name)
                            && other.path().parent().is_some_and(|parent| {
                                let parent = self.normalize_file_path(parent, cx);
                                let root = self.normalize_file_path(other.directory(), cx);
                                parent.strip_prefix(root).unwrap_or(&parent) == relative
                            })
                    })
            });
            let parent = if same_parent {
                parent.display().to_string()
            } else if relative.as_os_str().is_empty() {
                ".".into()
            } else {
                relative.display().to_string()
            };
            format!("{} — {parent}", name.to_string_lossy())
        } else {
            name.to_string_lossy().into_owned()
        }
    }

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
                    .when(cfg!(target_os = "macos"), |empty| {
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

    fn render_tab(
        &self,
        group: &TabGroup,
        tab: &WorkspaceTab,
        width: Rems,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = tab.id();
        let active = group.selected() == Some(id);
        let pending = tab.is_pending(cx);
        let TabMeta { title, tooltip, status, indicator, notice } = tab.meta(self, p, cx);
        let notice = notice
            .map(|notice| div().text_xs().text_color(p.muted()).child(notice).into_any_element());
        let tab_label = text::switch_tab(&title, &status);
        let drag_title = title.clone();
        let tab = ClosableTab::document(id, width, p, active, cx).render(
            |button, label| {
                button
                    .accessibility_label(tab_label)
                    .tooltip(format!("{tooltip} · {status}"))
                    .child(indicator)
                    .child(label.child(title))
                    .children(notice)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(index) = this.tab_index(id) {
                            this.select_tab(index, window, cx);
                        }
                    }))
            },
            |button| {
                button
                    .disabled(pending)
                    .tooltip_with_action(text::close_tab(), &CloseTab, None)
                    .accessibility_label(text::close_tab())
            },
            cx.listener(move |this, _, window, cx| {
                this.execute_tab_command(TabCommand::close(id), window, cx);
            }),
        );
        self.with_tab_interactions(tab, group.id(), id, drag_title, cx)
    }
}
