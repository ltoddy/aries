use crate::subagent::SubagentRepository;
use crate::tests::connect;

#[tokio::test]
async fn saving_the_same_agent_id_updates_the_existing_agent() -> toasty::Result<()> {
    let mut repo = SubagentRepository::new(connect().await?);
    assert!(repo.find_by_agent_id("agent-1").await?.is_none());

    let initial = repo
        .save("session-1", "agent-1", "/initial", "Initial", "first description", "first prompt")
        .await?;
    let updated = repo
        .save("session-1", "agent-1", "/updated", "Updated", "new description", "new prompt")
        .await?;

    assert_eq!(updated.id, initial.id);
    let saved = repo.find_by_agent_id("agent-1").await?.expect("agent should exist after saving");
    assert_eq!(saved.id, initial.id);
    assert_eq!(saved.session_id, "session-1");
    assert_eq!(saved.agent_id, "agent-1");
    assert_eq!(saved.name, "Updated");
    assert_eq!(saved.description, "new description");
    assert_eq!(saved.last_prompt, "new prompt");
    assert_eq!(saved.dir, "/updated");
    assert_eq!(repo.find_by_session_id("session-1").await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn finds_and_deletes_agents_only_in_the_requested_session() -> toasty::Result<()> {
    let mut repo = SubagentRepository::new(connect().await?);
    repo.save("session-1", "agent-1", "/workspace", "First", "description", "prompt").await?;
    repo.save("session-1", "agent-2", "/workspace", "Second", "description", "prompt").await?;
    repo.save("session-2", "agent-3", "/workspace", "Third", "description", "prompt").await?;

    let agents = repo.find_by_session_id("session-1").await?;
    let mut agent_ids: Vec<_> = agents.iter().map(|agent| agent.agent_id.as_str()).collect();
    agent_ids.sort_unstable();
    assert_eq!(agent_ids, ["agent-1", "agent-2"]);

    repo.delete_by_session_id("session-1").await?;
    assert!(repo.find_by_session_id("session-1").await?.is_empty());
    assert!(repo.find_by_agent_id("agent-3").await?.is_some());
    Ok(())
}
