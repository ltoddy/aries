use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use agent_client_protocol::v1::schema::{SessionUpdate, ToolCallContent, ToolCallLocation};
use gpui_kit::base::SelectableText;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::diff::{DiffFile, DiffMode, DiffState};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::*;

use crate::copy::copy_button;
use crate::i18n::conversation as text;
use crate::workspace::SessionView;
use crate::workspace::conversation::attachment::{Attachment, resource_uri};
use crate::workspace::conversation::model::Conversation;
use crate::workspace::conversation::model::tool_call::ToolCallState;
use crate::workspace::conversation::text::{DisclosureChevron, file_button, single_line};
use crate::workspace::diff::diff_body;
use crate::workspace::files::OpenFile;
use crate::workspace::settings::palette::Palette;

#[derive(IntoElement)]
struct ToolContent {
    index: usize,
    entries: Vec<AnyElement>,
    locations: Vec<ToolCallLocation>,
    session: WeakEntity<SessionView>,
    palette: Palette,
}

impl ToolContent {
    fn new(
        index: usize,
        entries: Vec<AnyElement>,
        locations: Vec<ToolCallLocation>,
        session: WeakEntity<SessionView>,
        palette: Palette,
    ) -> Self {
        Self { index, entries, locations, session, palette }
    }
}

impl RenderOnce for ToolContent {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { index, entries, locations, session, palette: p } = self;
        let mut file_buttons = Vec::new();
        if let Some(view) = session.upgrade() {
            let directory = view.read(cx).execution().directory();
            for (i, location) in locations.into_iter().enumerate() {
                if location.path.as_os_str().is_empty() {
                    continue;
                }
                let line = location
                    .line
                    .and_then(|line| usize::try_from(line).ok())
                    .and_then(NonZeroUsize::new);
                let path = single_line(location.path.to_string_lossy());
                let target = OpenFile::new(directory, location.path);
                let target = match line {
                    Some(line) => target.with_line(line),
                    None => target,
                };
                let label = match line {
                    Some(line) => format!("{path}:{line}"),
                    None => path,
                };
                file_buttons.push(file_button(
                    SharedString::from(format!("tool-location:{index}:{i}")),
                    label,
                    target,
                    session.clone(),
                ));
            }
        }
        div()
            .id(("tool-details", index))
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .items_start()
            .gap_1()
            .text_sm()
            .text_color(p.muted())
            .children(file_buttons)
            .children(entries)
    }
}

enum ToolDiffPreview {
    Diff { state: Entity<DiffState>, rows: usize, _subscription: Subscription },
    Unavailable,
}

impl ToolDiffPreview {
    fn new(patch: impl AsRef<str>, cx: &mut Context<Self>) -> Self {
        let patch = patch.as_ref();
        let Ok(files) = DiffFile::parse(patch) else {
            return Self::Unavailable;
        };
        if files.is_empty() {
            return Self::Unavailable;
        }
        let rows = patch.lines().skip(3).count();
        let state = cx.new(|cx| DiffState::new(files, cx).with_mode(DiffMode::Unified));
        let subscription = cx.observe(&state, |_, _, cx| cx.notify());
        Self::Diff { state, rows, _subscription: subscription }
    }
}

impl Render for ToolDiffPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self {
            Self::Diff { state, rows, .. } => {
                let row_height = f32::from(cx.theme().mono_font_size) / 10.;
                diff_body(state)
                    .w_full()
                    .h(rems((*rows as f32 * row_height + 0.5).clamp(3., 24.)))
                    .into_any_element()
            },
            Self::Unavailable => div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(text::patch_preview_failed())
                .into_any_element(),
        }
    }
}

#[derive(Clone)]
struct ToolPatch {
    text: SharedString,
    preview: Option<Entity<ToolDiffPreview>>,
}

impl ToolPatch {
    fn new(text: String) -> Self {
        Self { text: text.into(), preview: None }
    }

    fn toggle(&mut self, cx: &mut App) {
        if self.preview.is_some() {
            self.preview = None;
        } else {
            self.expand(cx);
        }
    }

    fn expand(&mut self, cx: &mut App) {
        self.preview = Some(cx.new(|cx| ToolDiffPreview::new(self.text.as_str(), cx)));
    }
}

#[derive(IntoElement)]
struct ToolDiff {
    id: SharedString,
    index: usize,
    content_index: usize,
    patch: Option<ToolPatch>,
    path: PathBuf,
    session: WeakEntity<SessionView>,
    line: Option<NonZeroUsize>,
}

impl ToolDiff {
    fn new(
        id: SharedString,
        index: usize,
        content_index: usize,
        patch: Option<ToolPatch>,
        path: impl Into<PathBuf>,
        session: WeakEntity<SessionView>,
    ) -> Self {
        Self { id, index, content_index, patch, path: path.into(), session, line: None }
    }

    fn with_line(mut self, line: Option<NonZeroUsize>) -> Self {
        self.line = line;
        self
    }
}

impl RenderOnce for ToolDiff {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, index, content_index, patch, path, session, line } = self;
        let filename = single_line(path.to_string_lossy());
        let target = session.upgrade().and_then(|session| {
            (!path.as_os_str().is_empty())
                .then(|| OpenFile::new(session.read(cx).execution().directory(), path))
        });
        let target = target.map(|target| match line {
            Some(line) => target.with_line(line),
            None => target,
        });
        let preview = patch.as_ref().and_then(|patch| patch.preview.clone());
        let copy = preview.as_ref().zip(patch.as_ref()).map(|(_, patch)| {
            copy_button(
                SharedString::from(format!("{id}:copy")),
                patch.text.clone(),
                text::copy_patch(),
            )
            .xsmall()
        });
        let expanded = preview.is_some();
        let toggle = patch.as_ref().map(|_| {
            let view = session.clone();
            Button::new(SharedString::from(format!("{id}:toggle")))
                .ghost()
                .xsmall()
                .compact()
                .accessibility_label(if expanded {
                    text::collapse_changes()
                } else {
                    text::expand_changes()
                })
                .on_click(move |_, _, cx| {
                    let _ = view.update(cx, |session, cx| {
                        session.with_timeline(|timeline, _, _| {
                            timeline.toggle_diff(index, content_index, cx);
                        });
                        cx.notify();
                    });
                })
                .child(DisclosureChevron::new(id.clone(), expanded))
        });
        let (button, label) = if let Some(target) = target {
            (
                Some(file_button(
                    SharedString::from(format!("{id}:open-file")),
                    filename,
                    target,
                    session,
                )),
                None,
            )
        } else {
            (None, Some(SelectableText::new(id, filename)))
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .items_start()
            .gap_1()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .children(toggle)
                    .children(button)
                    .children(label)
                    .children(copy),
            )
            .children(preview)
    }
}

pub struct ToolDiffs {
    patches: HashMap<usize, HashMap<usize, ToolPatch>>,
}
impl ToolDiffs {
    pub fn new() -> Self {
        Self { patches: HashMap::new() }
    }
    pub fn clear(&mut self) {
        self.patches.clear();
    }

    pub fn toggle(&mut self, index: usize, content_index: usize, cx: &mut App) {
        if let Some(patch) =
            self.patches.get_mut(&index).and_then(|patches| patches.get_mut(&content_index))
        {
            patch.toggle(cx);
        }
    }

    pub fn cache_tool_diffs(&mut self, index: usize, conversation: &Conversation, cx: &mut App) {
        let message = &conversation.messages()[index];
        let Some(tool) = message.tool_call() else {
            return;
        };
        if matches!(message.updates().last().map(|update| &update.update), Some(SessionUpdate::ToolCallUpdate(update)) if update.fields.content.is_none())
        {
            return;
        }
        self.build_tool_diffs(index, tool, cx);
    }

    pub fn rebuild_tool_diffs(&mut self, conversation: &Conversation, cx: &mut App) {
        self.patches.clear();
        for (index, message) in conversation.messages().iter().enumerate() {
            if let Some(tool) = message.tool_call() {
                self.build_tool_diffs(index, tool, cx);
            }
        }
    }

    fn build_tool_diffs(&mut self, index: usize, tool: &ToolCallState, cx: &mut App) {
        let mut previous = self.patches.remove(&index).unwrap_or_default();
        let mut patches = HashMap::new();
        for (content_index, content) in tool.call().content.iter().enumerate() {
            let ToolCallContent::Diff(diff) = content else { continue };
            let Some(text) = unified_patch(&diff.path, diff.old_text.as_deref(), &diff.new_text)
            else {
                continue;
            };
            let patch = match previous.remove(&content_index) {
                Some(previous) if previous.text.as_str() == text => previous,
                previous => {
                    let mut patch = ToolPatch::new(text);
                    if previous.is_some_and(|previous| previous.preview.is_some()) {
                        patch.expand(cx);
                    }
                    patch
                },
            };
            patches.insert(content_index, patch);
        }
        if !patches.is_empty() {
            self.patches.insert(index, patches);
        }
    }

    pub fn render(
        &self,
        index: usize,
        tool: &ToolCallState,
        p: Palette,
        session: WeakEntity<SessionView>,
    ) -> AnyElement {
        let patches = self.patches.get(&index);
        let diff_paths: HashSet<&Path> = tool
            .call()
            .content
            .iter()
            .filter_map(|content| match content {
                ToolCallContent::Diff(diff) => Some(diff.path.as_path()),
                _ => None,
            })
            .collect();
        let entries = tool
            .call()
            .content
            .iter()
            .enumerate()
            .filter_map(|(content_index, content)| {
                if let ToolCallContent::Content(content) = content {
                    resource_uri(&content.content)?;
                    return Some(
                        Attachment::from_content(index, content_index, &content.content, None, p)
                            .with_session(session.clone())
                            .into_any_element(),
                    );
                }
                let ToolCallContent::Diff(diff) = content else {
                    return None;
                };
                let line = tool.call().locations.iter().find_map(|location| {
                    (location.path == diff.path)
                        .then_some(location.line)
                        .flatten()
                        .and_then(|line| usize::try_from(line).ok())
                        .and_then(NonZeroUsize::new)
                });
                Some(
                    ToolDiff::new(
                        SharedString::from(format!("tool-content:{index}:{content_index}")),
                        index,
                        content_index,
                        patches.and_then(|patches| patches.get(&content_index)).cloned(),
                        &diff.path,
                        session.clone(),
                    )
                    .with_line(line)
                    .into_any_element(),
                )
            })
            .collect();
        let locations = tool
            .call()
            .locations
            .iter()
            .filter(|location| !diff_paths.contains(location.path.as_path()))
            .cloned()
            .collect();
        ToolContent::new(index, entries, locations, session, p).into_any_element()
    }
}

fn unified_patch(
    path: impl AsRef<Path>,
    old: Option<&str>,
    new: impl AsRef<str>,
) -> Option<String> {
    let path = path.as_ref();
    let new = new.as_ref();
    let path = path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    let original = format!("\"a/{path}\"");
    let modified = format!("\"b/{path}\"");
    let patch = similar::TextDiff::configure()
        .timeout(std::time::Duration::from_millis(100))
        .diff_lines(old.unwrap_or_default(), new)
        .unified_diff()
        .context_radius(3)
        .header(if old.is_some() { &original } else { "/dev/null" }, &modified)
        .missing_newline_hint(false)
        .to_string();
    (!patch.is_empty()).then(|| format!("diff --git {original} {modified}\n{patch}"))
}
