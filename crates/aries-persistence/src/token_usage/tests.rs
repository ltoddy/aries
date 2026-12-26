use jiff::Timestamp;

use crate::tests::connect;
use crate::token_usage::{TokenUsage, TokenUsageRepository};

async fn record_usage(repo: &mut TokenUsageRepository, cwd: &str) -> toasty::Result<TokenUsage> {
    repo.create(cwd, "provider", "model", 10, 4, 14, 2, 1, 0.5, 0.25, 0.125, 0.125, 1.0).await
}

#[tokio::test]
async fn updates_usage_by_id_without_changing_other_rows() -> toasty::Result<()> {
    let mut repo = TokenUsageRepository::new(connect().await?);
    let mut first = record_usage(&mut repo, "/workspace").await?;
    let other = record_usage(&mut repo, "/other").await?;

    let rows = repo.find_by_cwd("/workspace").await?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, first.id);
    assert_eq!(rows[0].provider, "provider");
    assert_eq!(rows[0].model, "model");
    assert_eq!(rows[0].total_tokens, 14);
    assert_eq!(rows[0].total_cost, 1.0);

    first.input_tokens = 20;
    first.output_tokens = 8;
    first.total_tokens = 28;
    first.cached_input_tokens = 4;
    first.reasoning_tokens = 2;
    first.input_cost = 1.0;
    first.output_cost = 0.5;
    first.cache_read_cost = 0.25;
    first.cache_write_cost = 0.25;
    first.total_cost = 2.0;
    repo.update_by_id(&first).await?;

    let rows = repo.find_by_cwd("/workspace").await?;
    assert_eq!(rows.len(), 1);
    let saved = &rows[0];
    assert_eq!(saved.id, first.id);
    assert_eq!(saved.input_tokens, 20);
    assert_eq!(saved.output_tokens, 8);
    assert_eq!(saved.total_tokens, 28);
    assert_eq!(saved.cached_input_tokens, 4);
    assert_eq!(saved.reasoning_tokens, 2);
    assert_eq!(saved.input_cost, 1.0);
    assert_eq!(saved.output_cost, 0.5);
    assert_eq!(saved.cache_read_cost, 0.25);
    assert_eq!(saved.cache_write_cost, 0.25);
    assert_eq!(saved.total_cost, 2.0);

    repo.delete_by_id(first.id).await?;
    assert!(repo.find_by_cwd("/workspace").await?.is_empty());
    let remaining = repo.find_by_cwd("/other").await?;
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, other.id);
    assert_eq!(remaining[0].total_tokens, 14);
    assert_eq!(remaining[0].total_cost, 1.0);
    Ok(())
}

#[tokio::test]
async fn filters_usage_by_time_and_deletes_a_batch() -> toasty::Result<()> {
    let mut db = connect().await?;
    let mut repo = TokenUsageRepository::new(db.clone());
    let before = record_usage(&mut repo, "/workspace").await?;
    let at_low = record_usage(&mut repo, "/workspace").await?;
    let at_high = record_usage(&mut repo, "/workspace").await?;
    let after = record_usage(&mut repo, "/workspace").await?;
    let low = Timestamp::from_second(10).expect("valid lower timestamp");
    let high = Timestamp::from_second(20).expect("valid upper timestamp");

    let later = Timestamp::from_second(30).expect("valid timestamp after the range");

    for (id, created_at) in [
        (before.id, Timestamp::UNIX_EPOCH),
        (at_low.id, low),
        (at_high.id, high),
        (after.id, later),
    ] {
        TokenUsage::filter(TokenUsage::fields().id().eq(id))
            .update()
            .created_at(created_at)
            .exec(&mut db)
            .await?;
    }

    let older = repo.find_by_created_at_less_than(low).await?;
    assert_eq!(older.iter().map(|usage| usage.id).collect::<Vec<_>>(), [before.id]);
    let range = repo.find_by_created_at_between(low, high).await?;
    let mut ids: Vec<_> = range.iter().map(|usage| usage.id).collect();
    ids.sort_unstable();
    assert_eq!(ids, [at_low.id, at_high.id]);

    repo.delete_by_id_in(ids).await?;
    let remaining = repo.find_by_cwd("/workspace").await?;
    let mut remaining_ids: Vec<_> = remaining.iter().map(|usage| usage.id).collect();
    remaining_ids.sort_unstable();
    assert_eq!(remaining_ids, [before.id, after.id]);
    Ok(())
}
