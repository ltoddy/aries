use crate::workspace::workspace_view::closable_tab::{ClosableTab, DocumentTabState};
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
        let shortcut = crate::keymap::TOGGLE_SIDEBAR_LABEL;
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
                let strip = div()
                    .flex()
                    .min_w_0()
                    .overflow_hidden()
                    .when(index > 0, |strip| strip.border_l_1().border_color(border).pl_2())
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

    fn render_tab(
        &self,
        group: &TabGroup,
        tab: &WorkspaceTab,
        width: Rems,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = tab.id();
        let state = DocumentTabState::new(id, group.selected(), self.active_id());
        let pending = tab.is_pending(cx);
        let TabMeta { title, tooltip, status, indicator, notice } = tab.meta(self, p, cx);
        let notice = notice
            .map(|notice| div().text_xs().text_color(p.muted()).child(notice).into_any_element());
        let tab_label = text::switch_tab(&title, &status);
        let drag_title = title.clone();
        let tab = ClosableTab::document(id, width, p, state, cx).render(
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
