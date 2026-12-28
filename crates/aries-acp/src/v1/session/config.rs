use std::hash_map;

use agent_client_protocol::v1::schema::{
    SessionConfigOption, SessionConfigOptionCategory, SessionConfigSelectGroup,
    SessionConfigSelectOption, SessionConfigSelectOptions, SessionConfigValueId, SessionMode,
    SessionModeId, SessionModeState,
};
use aries_extension::agent::AgentDefinition;
use aries_runtime::sandbox::SandboxMode;
use aries_runtime::session::SessionConfig;
use aries_settings::Setting;
use rig::completion::Effort;
use thiserror::Error;

pub fn config_options(
    setting: &Setting,
    current_sandbox_mode: SandboxMode,
    current_mode: impl Into<String>,
    agents: impl AsRef<[AgentDefinition]>,
    current_effort: Effort,
) -> Vec<SessionConfigOption> {
    vec![
        mode_option(current_mode, agents),
        model_effort_option(setting, current_effort),
        sandbox_mode_option(current_sandbox_mode),
    ]
}

fn mode_option(
    current: impl Into<String>,
    agents: impl AsRef<[AgentDefinition]>,
) -> SessionConfigOption {
    let current = current.into();
    let agents = agents.as_ref();
    let mut options: Vec<_> = vec![];

    for agent in agents {
        options.push(
            SessionConfigSelectOption::new(
                agent.frontmatter.name.clone(),
                agent.frontmatter.name.clone(),
            )
            .description(Some(agent.frontmatter.description.clone())),
        );
    }

    SessionConfigOption::select(
        SessionConfig::Mode.to_string(),
        SessionConfig::Mode.to_string(),
        current,
        SessionConfigSelectOptions::Ungrouped(options),
    )
    .description(
        "Agent mode determines how Aries processes your requests — configured via extensions.",
    )
    .category(SessionConfigOptionCategory::Mode)
}

fn model_effort_option(setting: &Setting, current_effort: Effort) -> SessionConfigOption {
    let active = setting.active_key();
    let mut current = String::new();
    let mut groups = Vec::<SessionConfigSelectGroup>::new();

    let efforts = hash_map! {
        "minimal" => "Prioritize a quick response for straightforward requests.".to_owned(),
        "low" => "Use light reasoning for routine tasks.".to_owned(),
        "medium" => "Balance reasoning depth and response time.".to_owned(),
        "high" => "Spend more time reasoning through complex tasks.".to_owned(),
        "xhigh" => "Allow extra reasoning for difficult multi-step problems.".to_owned(),
        "max" => "Use the model's highest reasoning effort when depth matters most.".to_owned(),
    };

    for model in setting.models() {
        let key = model.unique_key();
        if active == Some(model.key()) {
            current = serde_json::Value::from([key.as_str(), current_effort.as_str()]).to_string();
        }

        let options = model
            .effort
            .supported_levels
            .iter()
            .map(|level| {
                let value = serde_json::Value::from([key.as_str(), level.as_str()]).to_string();
                let value = SessionConfigValueId::new(value);
                let description = efforts.get(level.as_str()).cloned();
                SessionConfigSelectOption::new(value, level).description(description)
            })
            .collect::<Vec<_>>();
        let group = SessionConfigSelectGroup::new(key, &model.model, options);

        groups.push(group);
    }

    SessionConfigOption::select(
        SessionConfig::ModelEffort.to_string(),
        SessionConfig::ModelEffort.to_string(),
        current,
        SessionConfigSelectOptions::Grouped(groups),
    )
    .description("The language model that powers this session. Switch models to change providers, capabilities, or context window size.")
    .category(SessionConfigOptionCategory::Model)
}

fn sandbox_mode_option(current: SandboxMode) -> SessionConfigOption {
    let modes = [
        (SandboxMode::ReadOnly, "Request read-only access to workspace files for commands."),
        (SandboxMode::WorkspaceWrite, "Allow commands to read and modify workspace files."),
        (SandboxMode::Unrestricted, "Run commands without sandbox restrictions."),
    ];

    let options = modes
        .into_iter()
        .map(|(mode, description)| {
            SessionConfigSelectOption::new(mode.as_str(), mode.as_str()).description(description)
        })
        .collect::<Vec<_>>();

    SessionConfigOption::select(
        SessionConfig::SandboxMode.to_string(),
        SessionConfig::SandboxMode.to_string(),
        current.as_str(),
        options,
    )
        .description("Controls command sandbox permissions: read-only workspace access, workspace writes, or unrestricted access.")
        .category(SessionConfigOptionCategory::Other("sandbox".to_owned()))
}

#[derive(Debug, Error)]
#[error("session mode `{0}` not found")]
pub struct SessionModeError(String);

impl SessionModeError {
    pub fn new(mode: impl Into<String>) -> Self {
        Self(mode.into())
    }
}

pub fn modes(
    current: impl AsRef<str>,
    agents: impl AsRef<[AgentDefinition]>,
) -> Result<SessionModeState, SessionModeError> {
    let current = current.as_ref();
    let agents = agents.as_ref();
    let agent = agents
        .iter()
        .find(|agent| agent.frontmatter.name == current)
        .ok_or_else(|| SessionModeError::new(current))?;

    let available_modes = agents
        .iter()
        .map(|agent| {
            SessionMode::new(
                SessionModeId::new(agent.frontmatter.name.clone()),
                &agent.frontmatter.name,
            )
            .description(&agent.frontmatter.description)
        })
        .collect::<Vec<_>>();

    Ok(SessionModeState::new(SessionModeId::new(agent.frontmatter.name.clone()), available_modes))
}
