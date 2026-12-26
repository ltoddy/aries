use crate::tests::{connect, future, past};
use crate::tool_call::ToolCallRepository;

#[tokio::test]
async fn records_tool_calls_and_filters_by_creation_time() -> toasty::Result<()> {
    let mut repo = ToolCallRepository::new(connect().await?);
    let args = r#"{"file_path":"Cargo.toml"}"#;
    let tool_call = repo.create("/workspace", "tool-call-1", "Read", args, Some(10), true).await?;
    let high = future();
    let low = past();

    let recent = repo.find_by_created_at_greater_than(low).await?;
    assert_eq!(recent.len(), 1);
    let saved = &recent[0];
    assert_eq!(saved.id, tool_call.id);
    assert_eq!(saved.cwd, "/workspace");
    assert_eq!(saved.tool_call_id, "tool-call-1");
    assert_eq!(saved.tool_name, "Read");
    assert_eq!(saved.args, args);
    assert_eq!(saved.duration_ms, Some(10));
    assert!(saved.was_successful);

    assert!(repo.find_by_created_at_greater_than(high).await?.is_empty());
    assert!(repo.find_by_created_at_less_than(low).await?.is_empty());
    assert_eq!(repo.find_by_created_at_less_than(high).await?.len(), 1);

    repo.delete_by_id_in(vec![tool_call.id]).await?;
    assert!(repo.find_by_created_at_less_than(high).await?.is_empty());
    Ok(())
}
