use std::path::{Path, PathBuf};

use aries_extension::AgentExtensions;
use gpui_kit::assets::IconName;
use gpui_kit::*;
use thiserror::Error;

use crate::workspace::skill_editor::{SkillEditor, SkillEditorEvent};

const ENTRY_HEIGHT: f32 = 6.5;
const CATEGORIES: [&str; 4] = ["Skills", "Commands", "Hooks", "Agents"];
const CATEGORY_ICONS: [IconName; 4] =
    [IconName::BookOpen, IconName::Terminal, IconName::Zap, IconName::Bot];
const CATEGORY_DESCRIPTIONS: [&str; 4] = [
    "可按需加载的知识与工作流程",
    "可在会话中调用的自定义命令",
    "响应 Agent 事件的自动化配置",
    "具有独立指令与工具配置的子智能体",
];

struct ExtensionEntry {
    name: SharedString,
    description: SharedString,
    metadata: SharedString,
    location: SharedString,
    details: SharedString,
    is_skill: bool,
    path: PathBuf,
}

impl ExtensionEntry {
    fn new(
        name: impl AsRef<str>,
        description: impl AsRef<str>,
        metadata: impl Into<SharedString>,
        location: impl AsRef<Path>,
    ) -> Self {
        let name = name.as_ref();
        let description = description.as_ref();
        let location = location.as_ref();
        let metadata = metadata.into();
        let path = location.to_owned();
        let location = location.display().to_string();
        let details = SharedString::from(format!("{name}\n{description}\n{metadata}\n{location}"));
        Self {
            name: SharedString::from(name.to_owned()),
            description: SharedString::from(description.to_owned()),
            metadata,
            location: SharedString::from(location),
            details,
            is_skill: false,
            path,
        }
    }
}

struct ExtensionData {
    groups: [Vec<ExtensionEntry>; 4],
}

impl ExtensionData {
    fn new(extensions: AgentExtensions) -> Result<Self, LoadExtensionsError> {
        let skills = extensions
            .skills
            .iter()
            .map(|skill| {
                let mut entry = ExtensionEntry::new(
                    &skill.frontmatter.name,
                    &skill.frontmatter.description,
                    if skill.frontmatter.allowed_tools.is_empty() {
                        "允许工具：未指定".to_owned()
                    } else {
                        format!(
                            "允许工具：{}",
                            skill.frontmatter.allowed_tools.as_slice().join(", ")
                        )
                    },
                    &skill.location,
                );
                entry.is_skill = true;
                entry
            })
            .collect();
        let commands = extensions
            .commands
            .iter()
            .map(|command| {
                ExtensionEntry::new(
                    &command.frontmatter.name,
                    &command.frontmatter.description,
                    command
                        .frontmatter
                        .argument_hint
                        .as_ref()
                        .map(|hint| format!("参数：{hint}"))
                        .unwrap_or_default(),
                    command.location(),
                )
            })
            .collect();
        let hooks = extensions
            .hooks
            .iter()
            .map(|definition| {
                let mut events: Vec<_> = definition
                    .hooks
                    .0
                    .iter()
                    .map(|(event, matchers)| {
                        let matchers = matchers
                            .iter()
                            .map(|matcher| {
                                format!(
                                    "{}（{} 条）",
                                    matcher
                                        .matcher
                                        .as_deref()
                                        .filter(|matcher| !matcher.is_empty() && *matcher != "*")
                                        .unwrap_or("全部"),
                                    matcher.hooks.len()
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!("{event:?}：{matchers}")
                    })
                    .collect();
                events.sort();
                let name = definition
                    .location
                    .file_name()
                    .unwrap_or(definition.location.as_os_str())
                    .to_string_lossy();
                let mut entry = ExtensionEntry::new(
                    &name,
                    definition.description.as_deref().unwrap_or("Hook 配置"),
                    events.join(" · "),
                    &definition.location,
                );
                let config = serde_json::to_string_pretty(&definition.hooks)
                    .map_err(LoadExtensionsError::serialize)?;
                entry.details = SharedString::from(format!("{}\n\n{config}", entry.details));
                Ok(entry)
            })
            .collect::<Result<Vec<_>, LoadExtensionsError>>()?;
        let agents = extensions
            .agents
            .iter()
            .map(|agent| {
                ExtensionEntry::new(
                    &agent.frontmatter.name,
                    &agent.frontmatter.description,
                    format!(
                        "模型：{} · 工具：{}",
                        agent.frontmatter.model.as_deref().unwrap_or("继承"),
                        agent.frontmatter.tools_description()
                    ),
                    &agent.location,
                )
            })
            .collect();
        let mut groups: [Vec<ExtensionEntry>; 4] = [skills, commands, hooks, agents];
        for entries in &mut groups {
            entries.sort_by(|left, right| {
                left.name.cmp(&right.name).then_with(|| left.location.cmp(&right.location))
            });
        }
        Ok(Self { groups })
    }
}

mod render;

pub struct ExtensionsView {
    directory: Option<PathBuf>,
    agent_root: PathBuf,
    data: Option<ExtensionData>,
    category: usize,
    loading: bool,
    error: Option<String>,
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
                        this.error = Some(crate::error::details(&error));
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
    #[error("无法启动扩展加载运行时")]
    Runtime { source: std::io::Error },
    #[error("无法读取 Hook 配置")]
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
