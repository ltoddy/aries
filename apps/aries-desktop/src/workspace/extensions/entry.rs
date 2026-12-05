use std::path::PathBuf;

use aries_extension::{agent, command, hook, skill};
use gpui_kit::SharedString;

use crate::i18n::workspace as text;
use crate::workspace::extensions::LoadExtensionsError;

pub struct ExtensionEntry {
    pub name: SharedString,
    pub location: SharedString,
    pub path: PathBuf,
    description: Option<SharedString>,
    kind: EntryKind,
}

enum EntryKind {
    Skill(Option<String>),
    Command(Option<String>),
    Hook { events: Vec<HookEvent>, config: String },
    Agent { model: Option<String>, tools: ToolAccess },
}

impl EntryKind {
    fn skill(tools: &[String]) -> Self {
        Self::Skill((!tools.is_empty()).then(|| tools.join(", ")))
    }

    fn command(hint: Option<String>) -> Self {
        Self::Command(hint)
    }

    fn hook(events: Vec<HookEvent>, config: String) -> Self {
        Self::Hook { events, config }
    }

    fn agent(model: Option<String>, tools: ToolAccess) -> Self {
        Self::Agent { model, tools }
    }
}

enum ToolAccess {
    All,
    None,
    Only(String),
    Except(String),
}

impl ToolAccess {
    fn new(allowed: &[String], denied: &[String]) -> Self {
        if allowed.is_empty() {
            return if denied.is_empty() { Self::All } else { Self::Except(denied.join(", ")) };
        }
        let effective: Vec<_> =
            allowed.iter().filter(|name| !denied.contains(name)).map(String::as_str).collect();
        if effective.is_empty() { Self::None } else { Self::Only(effective.join(", ")) }
    }

    fn label(&self) -> String {
        match self {
            Self::All => text::all_tools().into(),
            Self::None => text::no_tools().into(),
            Self::Only(names) => names.clone(),
            Self::Except(names) => text::all_except(names),
        }
    }
}

struct HookEvent {
    name: String,
    matchers: Vec<(Option<String>, usize)>,
}

impl HookEvent {
    fn new(name: String, matchers: Vec<(Option<String>, usize)>) -> Self {
        Self { name, matchers }
    }

    fn label(&self) -> String {
        let matchers = self
            .matchers
            .iter()
            .map(|(matcher, count)| {
                text::matcher_count(matcher.as_deref().unwrap_or(text::all()), count)
            })
            .collect::<Vec<_>>()
            .join(", ");
        text::hook_matchers(&self.name, matchers)
    }
}

impl ExtensionEntry {
    fn new(name: String, description: Option<String>, path: PathBuf, kind: EntryKind) -> Self {
        Self {
            name: name.into(),
            description: description.map(Into::into),
            location: path.display().to_string().into(),
            path,
            kind,
        }
    }

    pub fn skill(skill: skill::SkillDefinition) -> Self {
        let meta = skill.frontmatter;
        let kind = EntryKind::skill(meta.allowed_tools.as_slice());
        Self::new(meta.name, Some(meta.description), skill.location, kind)
    }

    pub fn command(command: command::CommandDefinition) -> Self {
        let path = command.location().to_owned();
        let meta = command.frontmatter;
        Self::new(meta.name, Some(meta.description), path, EntryKind::command(meta.argument_hint))
    }

    pub fn hook(definition: hook::HooksDefinition) -> Result<Self, LoadExtensionsError> {
        let config = serde_json::to_string_pretty(&definition.hooks)
            .map_err(LoadExtensionsError::serialize)?;
        let mut events: Vec<_> = definition
            .hooks
            .0
            .into_iter()
            .map(|(event, matchers)| {
                let matchers = matchers
                    .into_iter()
                    .map(|matcher| {
                        (matcher.matcher.filter(|m| !m.is_empty() && m != "*"), matcher.hooks.len())
                    })
                    .collect();
                HookEvent::new(format!("{event:?}"), matchers)
            })
            .collect();
        events.sort_by(|left, right| left.name.cmp(&right.name));
        let path = definition.location;
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        Ok(Self::new(name, definition.description, path, EntryKind::hook(events, config)))
    }

    pub fn agent(agent: agent::AgentDefinition) -> Self {
        let meta = agent.frontmatter;
        let tools = ToolAccess::new(
            meta.tools.as_deref().unwrap_or_default(),
            meta.disallowed_tools.as_deref().unwrap_or_default(),
        );
        Self::new(
            meta.name,
            Some(meta.description),
            agent.location,
            EntryKind::agent(meta.model, tools),
        )
    }

    pub fn is_skill(&self) -> bool {
        matches!(self.kind, EntryKind::Skill(_))
    }

    pub fn description(&self) -> SharedString {
        self.description.clone().unwrap_or_else(|| text::hook_configuration().into())
    }

    pub fn metadata(&self) -> String {
        match &self.kind {
            EntryKind::Skill(None) => text::unspecified_tools().into(),
            EntryKind::Skill(Some(tools)) => text::allowed_tools(tools),
            EntryKind::Command(hint) => {
                hint.as_ref().map(text::command_arguments).unwrap_or_default()
            },
            EntryKind::Hook { events, .. } => {
                events.iter().map(HookEvent::label).collect::<Vec<_>>().join(" · ")
            },
            EntryKind::Agent { model, tools } => {
                text::agent_metadata(model.as_deref().unwrap_or(text::inherited()), tools.label())
            },
        }
    }

    pub fn details(&self) -> String {
        let mut details = format!(
            "{}\n{}\n{}\n{}",
            self.name,
            self.description(),
            self.metadata(),
            self.location
        );
        if let EntryKind::Hook { config, .. } = &self.kind {
            details.push_str("\n\n");
            details.push_str(config);
        }
        details
    }
}
