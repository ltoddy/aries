#[cfg(test)]
mod tests;

use jiff::Timestamp;
use toasty::Db;
use toasty::stmt::{Assign, IntoExpr};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, toasty::Embed)]
pub enum SubagentStatus {
    #[default]
    InProgress,
    Completed,
    Failed,
}

#[derive(Clone, Debug, toasty::Model)]
#[table = "subagents"]
pub struct Subagent {
    #[key]
    #[auto(increment)]
    pub id: u64,

    #[index]
    pub session_id: String,

    #[default(SubagentStatus::default())]
    pub status: SubagentStatus,

    #[unique]
    pub agent_id: String,

    pub name: String,
    pub description: String,
    pub last_prompt: String,
    pub last_output: Option<String>,
    pub dir: String,

    #[index]
    #[auto]
    pub created_at: Timestamp,
}

#[derive(Clone)]
pub struct SubagentRepository {
    db: Db,
}

impl SubagentRepository {
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    pub async fn save(
        &mut self,
        session_id: impl IntoExpr<String> + Assign<String>,
        agent_id: impl IntoExpr<String>,
        dir: impl IntoExpr<String> + Assign<String>,
        name: impl IntoExpr<String> + Assign<String>,
        description: impl IntoExpr<String> + Assign<String>,
        prompt: impl IntoExpr<String> + Assign<String>,
    ) -> toasty::Result<Subagent> {
        Subagent::upsert_by_agent_id(agent_id)
            .session_id(session_id)
            .status(SubagentStatus::InProgress)
            .name(name)
            .description(description)
            .last_prompt(prompt)
            .last_output(None)
            .dir(dir)
            .exec(&mut self.db)
            .await
    }

    pub async fn find_by_session_id(
        &mut self,
        session_id: impl IntoExpr<String>,
    ) -> toasty::Result<Vec<Subagent>> {
        Subagent::filter(Subagent::fields().session_id().eq(session_id))
            .order_by(Subagent::fields().created_at().asc())
            .exec(&mut self.db)
            .await
    }

    pub async fn find_by_agent_id(
        &mut self,
        agent_id: impl IntoExpr<String>,
    ) -> toasty::Result<Option<Subagent>> {
        Subagent::filter(Subagent::fields().agent_id().eq(agent_id))
            .first()
            .exec(&mut self.db)
            .await
    }

    pub async fn update_status_by_agent_id(
        &mut self,
        agent_id: impl IntoExpr<String>,
        status: impl Assign<SubagentStatus>,
    ) -> toasty::Result<()> {
        Subagent::update_by_agent_id(agent_id).status(status).exec(&mut self.db).await
    }

    pub async fn update_status_and_last_output_by_agent_id(
        &mut self,
        agent_id: impl IntoExpr<String>,
        status: impl Assign<SubagentStatus>,
        last_output: impl Assign<Option<String>>,
    ) -> toasty::Result<()> {
        Subagent::update_by_agent_id(agent_id)
            .status(status)
            .last_output(last_output)
            .exec(&mut self.db)
            .await
    }

    pub async fn delete_by_session_id(
        &mut self,
        session_id: impl IntoExpr<String>,
    ) -> toasty::Result<()> {
        Subagent::filter(Subagent::fields().session_id().eq(session_id))
            .delete()
            .exec(&mut self.db)
            .await
    }
}
