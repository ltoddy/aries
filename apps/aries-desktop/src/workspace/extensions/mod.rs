use std::path::{Path, PathBuf};
use std::sync::Arc;

use aries_extension::AgentExtensions;
use gpui_kit::assets::IconName;
use gpui_kit::*;
use thiserror::Error;

use self::entry::ExtensionEntry;
use crate::i18n::workspace as text;
use crate::workspace::skill_editor::{SkillEditor, SkillEditorEvent};

mod entry;
mod render;

const ENTRY_HEIGHT: f32 = 6.5;
type Label = fn() -> &'static str;
const CATEGORIES: [(&str, Label); 4] = [
    ("skills", text::skills),
    ("commands", text::commands),
    ("hooks", text::hooks),
    ("agents", text::agents),
];
const CATEGORY_ICONS: [IconName; 4] =
    [IconName::BookOpen, IconName::Terminal, IconName::Zap, IconName::Bot];
const CATEGORY_DESCRIPTIONS: [Label; 4] = [
    text::skills_description,
    text::commands_description,
    text::hooks_description,
    text::agents_description,
];

struct ExtensionData {
    groups: [Vec<Arc<ExtensionEntry>>; 4],
}

impl ExtensionData {
    fn new(extensions: AgentExtensions) -> Result<Self, LoadExtensionsError> {
        let skills =
            extensions.skills.into_iter().map(ExtensionEntry::skill).map(Arc::new).collect();
        let commands =
            extensions.commands.into_iter().map(ExtensionEntry::command).map(Arc::new).collect();
        let hooks = extensions
            .hooks
            .into_iter()
            .map(|definition| ExtensionEntry::hook(definition).map(Arc::new))
            .collect::<Result<Vec<_>, _>>()?;
        let agents =
            extensions.agents.into_iter().map(ExtensionEntry::agent).map(Arc::new).collect();
        let mut groups: [Vec<Arc<ExtensionEntry>>; 4] = [skills, commands, hooks, agents];
        for entries in &mut groups {
            entries.sort_by(|left, right| {
                left.name.cmp(&right.name).then_with(|| left.location.cmp(&right.location))
            });
        }
        Ok(Self { groups })
    }
}

pub struct ExtensionsView {
    directory: Option<PathBuf>,
    agent_root: PathBuf,
    data: Option<ExtensionData>,
    category: usize,
    loading: bool,
    error: Option<LoadExtensionsError>,
    list_focus: FocusHandle,
    scroll: [UniformListScrollHandle; 4],
    _task: Option<Task<()>>,
    editor: Option<Entity<SkillEditor>>,
    _editor_subscription: Option<Subscription>,
}

impl ExtensionsView {
    pub fn new(agent_root: impl Into<PathBuf>, cx: &mut Context<Self>) -> Self {
        Self {
            agent_root: agent_root.into(),
            directory: None,
            data: None,
            category: 0,
            loading: false,
            error: None,
            list_focus: cx.focus_handle().tab_stop(true),
            scroll: std::array::from_fn(|_| UniformListScrollHandle::new()),
            _task: None,
            editor: None,
            _editor_subscription: None,
        }
    }

    fn category_label(&self) -> &'static str {
        let (_, label) = CATEGORIES[self.category];
        label()
    }

    pub fn open(
        &mut self,
        directory: impl Into<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let directory = directory.into();
        if let Some(editor) = &self.editor {
            editor.update(cx, |editor, cx| editor.focus(window, cx));
        } else {
            self.list_focus.focus(window, cx);
        }
        if self.directory.as_ref() != Some(&directory) {
            self.directory = Some(directory);
            self.data = None;
            self.refresh(window, cx);
        } else if self.data.is_none() && !self.loading {
            self.refresh(window, cx);
        }
    }

    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(directory) = self.directory.clone() else { return };
        self._task = None;
        self.loading = true;
        self.error = None;
        let agent_root = self.agent_root.clone();
        let background =
            cx.background_executor().spawn(async move { load_extensions(&directory, &agent_root) });
        self._task = Some(cx.spawn_in(window, async move |this, cx| {
            let result = background.await;
            let _ = this.update_in(cx, |this, _, cx| {
                this.loading = false;
                match result {
                    Ok(data) => this.data = Some(data),
                    Err(error) => {
                        crate::error::log("无法读取 Agent 扩展", &error);
                        this.error = Some(error);
                    },
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn edit_skill(
        &mut self,
        location: impl Into<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let location = location.into();
        let editor = cx.new(|cx| SkillEditor::new(location, window, cx));
        editor.update(cx, |editor, cx| editor.focus(window, cx));
        self._editor_subscription =
            Some(cx.subscribe_in(&editor, window, |this, editor, event, window, cx| {
                match event {
                    SkillEditorEvent::Saved => this.refresh(window, cx),
                    SkillEditorEvent::Closed => {
                        let restore_focus = editor.read(cx).is_focused(window, cx);
                        this.editor = None;
                        this._editor_subscription = None;
                        if restore_focus {
                            this.list_focus.focus(window, cx);
                        }
                    },
                }
                cx.notify();
            }));
        self.editor = Some(editor);
        cx.notify();
    }
}

#[derive(Debug, Error)]
enum LoadExtensionsError {
    #[error("{}", text::extension_runtime_error())]
    Runtime { source: std::io::Error },
    #[error("{}", text::hook_config_error())]
    Serialize { source: serde_json::Error },
}

impl LoadExtensionsError {
    fn runtime(source: std::io::Error) -> Self {
        Self::Runtime { source }
    }

    fn serialize(source: serde_json::Error) -> Self {
        Self::Serialize { source }
    }
}

fn load_extensions(
    directory: impl AsRef<Path>,
    agent_root: impl AsRef<Path>,
) -> Result<ExtensionData, LoadExtensionsError> {
    let directory = directory.as_ref();
    let agent_root = agent_root.as_ref();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(LoadExtensionsError::runtime)?;
    ExtensionData::new(runtime.block_on(AgentExtensions::new(directory, agent_root)))
}
