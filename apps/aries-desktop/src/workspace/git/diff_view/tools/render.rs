use std::rc::Rc;

use crate::workspace::git::diff_operations::DiscardBackupEntry;
use crate::workspace::git::diff_view::tools::*;
use crate::workspace::git::repository::PATCH_CONTEXT_LINES;

#[derive(Clone)]
struct MenuTarget {
    view: WeakEntity<GitDiffView>,
    snapshot: Rc<ToolSnapshot>,
}

impl MenuTarget {
    fn new(view: &GitDiffView, cx: &Context<GitDiffView>) -> Self {
        Self { view: cx.weak_entity(), snapshot: Rc::new(view.tool_snapshot()) }
    }

    fn current_view<'a>(&self, cx: &'a App) -> Option<&'a GitDiffView> {
        let view = self.view.upgrade()?.read(cx);
        self.snapshot.is_current(view).then_some(view)
    }

    fn listener(
        self,
        run: impl Fn(&mut GitDiffView, &mut Window, &mut Context<GitDiffView>) + 'static,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        move |_, window, cx| {
            let _ = self.view.update(cx, |view, cx| {
                if self.snapshot.is_current(view) {
                    run(view, window, cx);
                }
            });
        }
    }

    fn command(
        &self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut GitDiffView, &mut Window, &mut Context<GitDiffView>) + 'static,
    ) -> PopupMenuItem {
        PopupMenuItem::new(label).on_click(self.clone().listener(run))
    }

    fn dropdown(
        self,
        button: Button,
        items: impl Fn(&Self, PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> AnyElement {
        button
            .dropdown_menu(move |menu, window, cx| items(&self, menu, window, cx))
            .into_any_element()
    }
}

impl GitDiffView {
    pub fn controls_busy(&self, cx: &App) -> bool {
        self.loading
            || self.owner.upgrade().is_none_or(|owner| {
                let panel = owner.read(cx).git_panel();
                panel.directory() != self.directory || panel.is_index_busy()
            })
    }

    pub fn writes_busy(&self, cx: &App) -> bool {
        self.error.is_some() || self.controls_busy(cx)
    }

    pub fn scope_available(&self, scope: ToolScope) -> bool {
        if self.patch.is_empty() {
            return false;
        }
        if scope == ToolScope::File {
            return true;
        }
        self.model.as_ref().is_some_and(|model| model.partial_error().is_none())
            && self.scope_patch(scope).is_some()
    }

    pub fn render_write_action(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(target) = &self.target else {
            return div().into_any_element();
        };
        let (label, action) = match target.group {
            ChangeGroup::Unstaged => (text::stage_file(), DiffAction::stage()),
            ChangeGroup::Staged => (text::unstage_file(), DiffAction::unstage()),
        };
        Button::new("diff-index-operation")
            .small()
            .compact()
            .secondary()
            .label(label)
            .disabled(self.writes_busy(cx) || !self.scope_available(ToolScope::file()))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.request_change(action, ToolScope::file(), window, cx);
            }))
            .into_any_element()
    }

    pub fn render_block_navigation(&self, cx: &mut Context<Self>) -> AnyElement {
        let count = self.model.as_ref().map_or(0, |model| model.blocks().len());
        let target = MenuTarget::new(self, cx);
        let arrow = |id: &'static str, icon: IconName, label: &'static str, backwards| {
            Button::new(id)
                .small()
                .ghost()
                .compact()
                .icon(icon)
                .tooltip(label)
                .accessibility_label(label)
                .disabled(count == 0)
                .on_click(
                    target.clone().listener(move |this, _, cx| this.move_block(backwards, cx)),
                )
        };
        let selector = Button::new("diff-block-selector")
            .small()
            .ghost()
            .compact()
            .font_family(cx.theme().mono_font_family.clone())
            .label(text::block_position(
                self.current_block
                    .map(|index| (index + 1).to_string())
                    .unwrap_or_else(|| "—".into()),
                count,
            ))
            .dropdown_caret(true)
            .disabled(count == 0);
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .child(arrow("previous-diff-change", IconName::ChevronUp, text::previous_block(), true))
            .child(arrow("next-diff-change", IconName::ChevronDown, text::next_block(), false))
            .child(target.dropdown(selector, |target, mut menu, _, cx| {
                let Some(this) = target.current_view(cx) else { return menu };
                if let Some(model) = &this.model {
                    for block in model.blocks() {
                        let index = block.index();
                        let item = target.command(
                            text::block_lines(index + 1, block.count()),
                            move |this, _, cx| this.choose_block(index, cx),
                        );
                        menu = menu.item(item.checked(this.current_block == Some(index)));
                    }
                }
                menu.scrollable(true)
            }))
            .into_any_element()
    }

    pub fn render_file_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let button = Button::new("diff-file-menu")
            .small()
            .ghost()
            .compact()
            .icon(IconName::Ellipsis)
            .accessibility_label(text::diff_actions())
            .tooltip(text::diff_actions())
            .disabled(!self.is_open());
        MenuTarget::new(self, cx).dropdown(button, MenuTarget::file_menu_items)
    }

    fn has_diff_text(&self, cx: &App) -> bool {
        self.error.is_none()
            && self
                .state
                .read(cx)
                .files()
                .first()
                .is_some_and(|file| !file.is_binary() && file.source_lines().next().is_some())
    }
}

impl MenuTarget {
    fn file_menu_items(
        &self,
        menu: PopupMenu,
        window: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let Some(view) = self.current_view(cx) else { return menu };
        let Some(target) = view.target() else { return menu };
        let unstaged = target.group() == ChangeGroup::Unstaged;
        let state = view.state.read(cx);
        let deleted =
            unstaged && state.files().first().is_some_and(|file| file.modified_path().is_none());
        let busy = view.controls_busy(cx);
        let restore_available = !busy && !view.backups.is_empty();
        let refresh = self.command(text::refresh_diff(), |this, _, cx| {
            if !this.controls_busy(cx) {
                this.refresh(cx);
            }
        });
        let context = self.command(text::show_diff_context(), |this, _, cx| {
            if !this.has_diff_text(cx) {
                return;
            }
            this.state.update(cx, |state, cx| {
                let lines = state.context_lines().is_none().then_some(PATCH_CONTEXT_LINES as usize);
                state.set_context_lines(lines, cx);
            });
            this.sync_split_context(cx);
        });
        let menu = menu
            .item(self.command(text::view_full_file(), GitDiffView::open_source).disabled(deleted))
            .item(refresh.disabled(busy))
            .item(
                context.checked(state.context_lines().is_none()).disabled(!view.has_diff_text(cx)),
            )
            .separator();
        let discardable =
            unstaged && view.model.as_ref().is_some_and(|model| model.is_discardable());
        let discard_disabled = view.writes_busy(cx) || !view.scope_available(ToolScope::file());
        let label = text::restore_discarded();
        let menu = if restore_available {
            let target = self.clone();
            menu.submenu(label, window, cx, move |menu, window, cx| {
                target.restore_items(menu, window, cx)
            })
        } else {
            menu.item(PopupMenuItem::new(label).disabled(true))
        };
        menu.when(discardable, |menu| {
            let discard = self.command(text::discard_file(), |this, window, cx| {
                this.request_change(DiffAction::discard(), ToolScope::file(), window, cx);
            });
            menu.item(discard.danger().disabled(discard_disabled))
        })
    }

    fn restore_items(&self, mut menu: PopupMenu, window: &Window, cx: &App) -> PopupMenu {
        let Some(view) = self.current_view(cx) else { return menu };
        for backup in view.backups.iter().rev() {
            let label = format!(
                "{} · {}",
                backup.path().display(),
                backup.directory().file_name().unwrap_or_default().to_string_lossy()
            );
            let target = self.clone();
            let backup = backup.clone();
            menu = menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
                target.restore_backup(backup.clone(), window, cx);
            }));
        }
        menu.scrollable(true).max_w(window.rem_size() * 32.)
    }

    fn restore_backup(&self, backup: DiscardBackupEntry, window: &mut Window, cx: &mut App) {
        let target = self.clone();
        window.defer(cx, move |window, cx| {
            let Some(diff) = target.current_view(cx) else { return };
            if diff.controls_busy(cx)
                || !diff.backups.iter().any(|entry| {
                    entry.directory() == backup.directory()
                        && entry.root() == backup.root()
                        && entry.path() == backup.path()
                })
            {
                return;
            }
            let owner = diff.owner.clone();
            let _ = owner.update(cx, |session, cx| {
                session.with_git_panel(|panel| panel.restore_diff(backup, window, cx));
            });
        });
    }
}
