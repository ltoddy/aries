use crate::tests::{connect, future};
use crate::token_audit::TokenAuditRepository;

#[tokio::test]
async fn records_savings_and_deletes_matching_audits() -> toasty::Result<()> {
    let mut repo = TokenAuditRepository::new(connect().await?);

    let audit = repo.create("compaction", 100, 60).await?;
    let zero = repo.create("empty", 0, 10).await?;
    let cutoff = future();
    let audits = repo.find_by_created_at_less_than(cutoff).await?;
    assert_eq!(audits.len(), 2);

    let saved = audits.iter().find(|entry| entry.id == audit.id).expect("audit should be saved");
    assert_eq!(saved.command, "compaction");
    assert_eq!(saved.original_tokens, 100);
    assert_eq!(saved.optimized_tokens, 60);
    assert_eq!(saved.saved_tokens, 40);
    assert_eq!(saved.savings_percent, 40.0);

    let empty =
        audits.iter().find(|entry| entry.id == zero.id).expect("empty audit should be saved");
    assert_eq!(empty.saved_tokens, 0);
    assert_eq!(empty.savings_percent, 0.0);

    repo.delete_by_id_in(vec![audit.id]).await?;
    let remaining = repo.find_by_created_at_less_than(cutoff).await?;
    assert_eq!(remaining.iter().map(|entry| entry.id).collect::<Vec<_>>(), [zero.id]);
    Ok(())
}
