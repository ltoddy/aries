use std::path::Path;
use std::sync::Arc;

use gpui_kit::component::diff::{DiffFile, DiffFileStatus, DiffSide};
use gpui_kit::{AppContext, Context, Window};

use crate::error::details;
use crate::i18n::tools as text;
use crate::workspace::git::diff_patch::{DiffPatch, PatchError};
use crate::workspace::git::diff_view::continuous::document::{
    ContinuousDocument, DISPLAY_CONTEXT_LINES,
};
use crate::workspace::git::diff_view::continuous::{ContinuousDiff, ContinuousSelection};
use crate::workspace::git::diff_view::overview::UnifiedOverview;
use crate::workspace::git::diff_view::{DiffTarget, GitDiffView};
use crate::workspace::git::error::DiffLoadError;
use crate::workspace::git::repository::{PATCH_CONTEXT_LINES, read_file_diff};

struct LoadedDiff {
    patch: Arc<String>,
    display_patch: Arc<String>,
    files: Vec<DiffFile>,
    model: Result<Option<Arc<DiffPatch>>, PatchError>,
    document: Option<Arc<ContinuousDocument>>,
    overview: Option<Arc<UnifiedOverview>>,
}

impl LoadedDiff {
    fn read(
        directory: &Path,
        target: DiffTarget,
        previous_patch: &str,
        previous_display_patch: &str,
    ) -> Result<Option<Self>, DiffLoadError> {
        let patch = read_file_diff(directory, target.path(), target.group(), PATCH_CONTEXT_LINES)
            .map_err(DiffLoadError::from)?;
        let display_patch =
            read_file_diff(directory, target.path(), target.group(), DISPLAY_CONTEXT_LINES)
                .map_err(DiffLoadError::from)?;
        if patch == previous_patch && display_patch == previous_display_patch {
            return Ok(None);
        }
        let files = DiffFile::parse(&display_patch)
            .map_err(|error| DiffLoadError::display_patch(target.path, error))?;
        let model = if patch.is_empty() {
            Ok(None)
        } else {
            DiffPatch::parse(&patch).map(|model| Some(Arc::new(model)))
        };
        let parsed = if display_patch.as_bytes().contains(&0) {
            None
        } else {
            git2::Diff::from_buffer(display_patch.as_bytes()).ok()
        };
        let overview = parsed.as_ref().and_then(UnifiedOverview::from_diff).map(Arc::new);
        let document = match (files.as_slice(), &parsed) {
            ([file], Some(diff)) if !requires_unified_view(file) => {
                ContinuousDocument::from_diff(diff)
                    .filter(|doc| {
                        doc.row_count(DiffSide::Original) > 0
                            && doc.row_count(DiffSide::Modified) > 0
                    })
                    .map(Arc::new)
            },
            _ => None,
        };
        Ok(Some(Self {
            patch: Arc::new(patch),
            display_patch: Arc::new(display_patch),
            files,
            model,
            document,
            overview,
        }))
    }
}

impl GitDiffView {
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.reload(true, cx);
    }

    pub fn refresh_silent(&mut self, cx: &mut Context<Self>) {
        self.reload(false, cx);
    }

    fn reload(&mut self, show_loading: bool, cx: &mut Context<Self>) {
        let (Some(target), Some(mut window_context)) = (self.target.clone(), self.window.clone())
        else {
            return;
        };
        if self.loading {
            self.pending = true;
            self.spinner |= show_loading;
            return;
        }
        self.loading = true;
        self.spinner = show_loading;
        self.pending = false;
        let directory = self.directory.clone();
        let previous_patch = self.patch.clone();
        let previous_display_patch = self.display_patch.clone();
        let revision = self.revision;
        self.task = Some(cx.spawn(async move |view, cx| {
            let result = cx
                .background_spawn(async move {
                    LoadedDiff::read(&directory, target, &previous_patch, &previous_display_patch)
                })
                .await;
            let _ = view.update_in(&mut window_context, |this, window, cx| {
                if this.revision != revision {
                    return;
                }
                this.loading = false;
                let spinner = std::mem::take(&mut this.spinner);
                let mut changed = false;
                match result {
                    Ok(result) => {
                        if let Some(loaded) = result {
                            this.apply_loaded_diff(loaded, window, cx);
                            changed = true;
                        }
                        changed |= this.error.take().is_some();
                    },
                    Err(error) => {
                        let message = details(&error);
                        changed |= this.error.as_deref() != Some(&message);
                        this.error = Some(message);
                    },
                }
                if std::mem::take(&mut this.pending) {
                    this.reload(spinner, cx);
                }
                if changed || !this.loading {
                    cx.notify();
                }
            });
        }));
        if show_loading {
            cx.notify();
        }
    }

    fn apply_loaded_diff(
        &mut self,
        loaded: LoadedDiff,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let LoadedDiff { patch, display_patch, files, model, document, overview } = loaded;
        self.overview = overview;
        self.set_document(files, document, window, cx);
        self.patch = patch;
        self.display_patch = display_patch;
        match model {
            Ok(model) => {
                self.current_block =
                    model.as_ref().filter(|model| !model.blocks().is_empty()).map(|_| 0);
                self.model = model;
                self.tool_error = None;
            },
            Err(error) => {
                self.model = None;
                self.current_block = None;
                self.tool_error = Some(text::partial_unavailable(details(&error)));
            },
        }
        let location = self.location.take();
        self.selection_snapshot = None;
        self.selected_scope = None;
        self.selected_count = 0;
        if let Some(position) = location.filter(|_| self.model.is_some()) {
            self.set_location(position.clone(), cx);
            self.reveal_position(position, cx);
        } else if self.current_block.is_some() {
            self.choose_block(0, cx);
        }
        self.update_search(cx);
    }

    fn set_document(
        &mut self,
        files: Vec<DiffFile>,
        document: Option<Arc<ContinuousDocument>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focused = self.is_focused(window, cx);
        self.continuous = document.zip(files.first()).map(|(doc, file)| {
            let split = cx.new(|cx| ContinuousDiff::new(doc, file, window, cx));
            let sub = cx.subscribe(
                &split,
                |this, origin, selection: &Option<ContinuousSelection>, cx| {
                    if this.split() == Some(&origin) && this.error.is_none() {
                        this.set_split_selection(selection.as_ref(), cx);
                    }
                },
            );
            (split, sub)
        });
        self.state.update(cx, |state, cx| state.set_files(files, cx));
        self.sync_split_context(cx);
        if focused {
            self.focus(window, cx);
        }
    }
}

fn requires_unified_view(file: &DiffFile) -> bool {
    file.is_binary()
        || matches!(
            file.status(),
            DiffFileStatus::Added
                | DiffFileStatus::Deleted
                | DiffFileStatus::Conflicted
                | DiffFileStatus::Unchanged
        )
}
