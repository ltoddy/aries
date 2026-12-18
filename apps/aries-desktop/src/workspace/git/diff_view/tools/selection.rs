use crate::workspace::git::diff_view::tools::*;

impl GitDiffView {
    pub fn selection_changed(&mut self, cx: &mut Context<Self>) {
        if self.split().is_none() {
            self.update_line_selection(self.state.read(cx).selected_lines(), cx);
        }
    }

    pub fn update_line_selection(
        &mut self,
        selection: Option<DiffLineRange>,
        cx: &mut Context<Self>,
    ) {
        if self.selection_snapshot == selection {
            return;
        }
        self.selection_snapshot = selection.clone();
        self.selected_scope = None;
        self.selected_count = 0;
        let Some(range) = selection else {
            return;
        };
        if !self.state.read(cx).files().first().is_some_and(|file| file.path() == range.path()) {
            return;
        }
        let Some(model) = &self.model else {
            return;
        };
        let result = (|| -> Result<PatchScope> {
            let anchor = endpoint(range.side(), range.start())?;
            let head = endpoint(range.end_side(), range.end())?;
            let selection = LineSelection::from_endpoints(model, anchor, head)?;
            Ok(PatchScope::lines(selection))
        })();
        if let Ok(scope) = result {
            self.selected_count = model.selected_changed_line_count(&scope).unwrap_or(0);
            if self.selected_count > 0 {
                self.selected_scope = Some(scope);
            }
            let position =
                DiffLinePosition::new(range.path().clone(), range.end_side(), range.end());
            self.set_location(position, cx);
        }
    }

    pub fn set_location(&mut self, position: DiffLinePosition, cx: &mut Context<Self>) {
        self.current_block = self.model.as_ref().and_then(|model| {
            let source = model.source_position(endpoint(position.side(), position.line()).ok()?)?;
            model.blocks().iter().find(|block| block.contains(source)).map(ChangeBlock::index)
        });
        self.location = Some(position);
        cx.notify();
    }

    pub fn scope_patch(&self, scope: ToolScope) -> Option<PatchScope> {
        match scope {
            ToolScope::File => Some(PatchScope::file()),
            ToolScope::Block => {
                let model = self.model.as_ref()?;
                let index = self.current_block?;
                model.blocks().iter().find(|block| block.index() == index).map(ChangeBlock::scope)
            },
            ToolScope::Lines => self.selected_scope.clone(),
        }
    }

    pub fn selection_menu(&mut self, mut menu: PopupMenu, cx: &mut Context<Self>) -> PopupMenu {
        self.selection_changed(cx);
        let Some(target) = &self.target else {
            return menu;
        };
        let Some(range) = &self.selection_snapshot else {
            return menu.item(PopupMenuItem::new(text::select_changed_lines()).disabled(true));
        };
        let block = self.model.as_ref().and_then(|model| {
            let start = model.source_position(endpoint(range.side(), range.start()).ok()?)?;
            let end = model.source_position(endpoint(range.end_side(), range.end()).ok()?)?;
            let blocks = model.blocks();
            let start = blocks.iter().find(|block| block.contains(start))?;
            let end = blocks.iter().find(|block| block.contains(end))?;
            (start.index() == end.index()).then_some(start.index())
        });
        let action = match target.group {
            ChangeGroup::Unstaged => DiffAction::stage(),
            ChangeGroup::Staged => DiffAction::unstage(),
        };
        let discardable = target.group == ChangeGroup::Unstaged
            && self.model.as_ref().is_some_and(|model| model.is_discardable());
        let mut snapshot = self.tool_snapshot();
        snapshot.block = block;
        snapshot.available[1] = block.is_some()
            && self.model.as_ref().is_some_and(|model| model.partial_error().is_none());
        let busy = self.writes_busy(cx);
        let scopes = [
            (ToolScope::lines(), text::selected_line_count(self.selected_count)),
            (
                ToolScope::block(),
                block.map_or_else(
                    || text::select_one_block().to_owned(),
                    |index| text::selected_block(index + 1),
                ),
            ),
        ];
        for (scope, name) in &scopes {
            let view = cx.weak_entity();
            let snapshot = snapshot.clone();
            let scope = *scope;
            menu = menu.item(
                PopupMenuItem::new(match target.group {
                    ChangeGroup::Unstaged => text::stage_scope(name),
                    ChangeGroup::Staged => text::unstage_scope(name),
                })
                .disabled(busy || !snapshot.scope_available(scope))
                .on_click(move |_, window, cx| {
                    let _ = view.update(cx, |this, cx| {
                        if this.restore_tool_snapshot(&snapshot, cx) {
                            this.request_change(action, scope, window, cx);
                        }
                    });
                }),
            );
        }
        if discardable {
            menu = menu.item(PopupMenuItem::separator());
            for (scope, name) in scopes {
                let view = cx.weak_entity();
                let snapshot = snapshot.clone();
                menu = menu.item(
                    PopupMenuItem::new(text::discard_scope_prompt(name))
                        .icon(IconName::Trash)
                        .disabled(busy || !snapshot.scope_available(scope))
                        .on_click(move |_, window, cx| {
                            let _ = view.update(cx, |this, cx| {
                                if this.restore_tool_snapshot(&snapshot, cx) {
                                    this.request_change(DiffAction::discard(), scope, window, cx);
                                }
                            });
                        }),
                );
            }
        }
        menu
    }

    pub fn request_change(
        &mut self,
        action: DiffAction,
        scope: ToolScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.writes_busy(cx) || !self.scope_available(scope) {
            return;
        }
        let Some(target) = &self.target else {
            return;
        };
        if action == DiffAction::discard()
            && self.model.as_ref().is_none_or(|model| !model.is_discardable())
        {
            return;
        }
        let Some(patch_scope) = self.scope_patch(scope) else {
            return;
        };
        let request = DiffRequest::new(
            self.directory.clone(),
            target.path.clone(),
            target.group,
            self.patch.clone(),
            patch_scope,
            action,
        );
        let owner = self.owner.clone();
        if action == DiffAction::discard() {
            if target.group != ChangeGroup::Unstaged {
                return;
            }
            let path = target.path.clone();
            window.open_alert_dialog(cx, move |dialog, _, _| {
                let owner = owner.clone();
                let request = request.clone();
                dialog
                    .title(text::discard_title(scope.label()))
                    .description(text::discard_description(path.display(), scope.label()))
                    .confirm()
                    .ok_text(text::discard_changes())
                    .ok_variant(ButtonVariant::Danger)
                    .cancel_text(text::cancel())
                    .on_ok(move |_, window, cx| {
                        dispatch_change(owner.clone(), request.clone(), window, cx);
                        true
                    })
            });
        } else {
            dispatch_change(owner, request, window, cx);
        }
    }

    pub fn choose_block(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(model) = &self.model else {
            return;
        };
        let Some(block) = model.blocks().iter().find(|block| block.index() == index) else {
            return;
        };
        let Some(line) = model
            .source_lines()
            .iter()
            .find(|line| block.contains(line.position()) && line.is_changed())
        else {
            return;
        };
        let Some(file) = self.state.read(cx).files().first() else {
            return;
        };
        let (side, number) = match (line.modified_line(), line.original_line()) {
            (Some(number), _) => (DiffSide::Modified, number),
            (_, Some(number)) => (DiffSide::Original, number),
            _ => return,
        };
        let position = DiffLinePosition::new(file.path().clone(), side, number as usize);
        self.current_block = Some(index);
        self.location = Some(position.clone());
        self.reveal_position(position, cx);
        cx.notify();
    }

    pub fn move_block(&mut self, backwards: bool, cx: &mut Context<Self>) {
        let count = self.model.as_ref().map_or(0, |model| model.blocks().len());
        if count == 0 {
            return;
        }
        let next = match (self.current_block, backwards) {
            (Some(current), true) => (current + count - 1) % count,
            (Some(current), false) => (current + 1) % count,
            (None, true) => count - 1,
            (None, false) => 0,
        };
        self.choose_block(next, cx);
    }

    pub fn marker_actions(
        &self,
        snapshot: &ToolSnapshot,
        position: &DiffLinePosition,
    ) -> Vec<(usize, DiffAction, &'static str)> {
        snapshot
            .resolve(&self.directory, self.target.as_ref(), self.revision, &self.patch, || {
                self.resolve_marker_actions(position)
            })
            .unwrap_or_default()
    }

    fn resolve_marker_actions(
        &self,
        position: &DiffLinePosition,
    ) -> Vec<(usize, DiffAction, &'static str)> {
        let Some(target) = self.target.as_ref() else {
            return Vec::new();
        };
        let Some(model) = self.model.as_ref() else {
            return Vec::new();
        };
        let Some((block, action)) = change_action(model, target.group, position) else {
            return Vec::new();
        };
        let index = block.index();
        let mut actions = vec![(index, action, action_label(action))];
        if target.group == ChangeGroup::Unstaged
            && model.is_discardable()
            && block.is_single_sided()
        {
            let discard = DiffAction::discard();
            actions.push((index, discard, action_label(discard)));
        }
        actions
    }

    pub fn apply_marker_action(
        &mut self,
        snapshot: &ToolSnapshot,
        position: DiffLinePosition,
        action: DiffAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.writes_busy(cx) {
            return;
        }
        let Some((index, _, _)) = self
            .marker_actions(snapshot, &position)
            .into_iter()
            .find(|(_, current, _)| *current == action)
        else {
            return;
        };
        self.current_block = Some(index);
        self.location = Some(position);
        self.request_change(action, ToolScope::block(), window, cx);
    }
}
