use jiff::Timestamp;

use crate::session::{Session, SessionRepository};
use crate::tests::connect;

#[tokio::test]
async fn finds_updates_and_deletes_sessions() -> toasty::Result<()> {
    let mut repo = SessionRepository::new(connect().await?);

    let first = repo.create("session-1", "/workspace", "/", "/tmp/session-1.jsonl").await?;
    let second = repo.create("session-2", "/other", "/", "/tmp/session-2.jsonl").await?;
    assert!(!first.archived);
    assert!(!first.has_title());
    assert_eq!(first.title(), "Untitled Session");
    assert_eq!(repo.find().await?.len(), 2);
    let local = repo.find_by_cwd("/workspace").await?;
    assert_eq!(local.iter().map(|s| s.id).collect::<Vec<_>>(), [first.id]);

    let sessions =
        repo.find_by_session_id_in(vec!["session-2".to_owned(), "missing".to_owned()]).await?;
    assert_eq!(sessions.iter().map(|s| s.id).collect::<Vec<_>>(), [second.id]);

    repo.update_title_by_session_id("session-1", Some("title".to_owned())).await?;
    let titled = repo.find_by_title(Some("title".to_owned())).await?;
    assert_eq!(titled.len(), 1);
    assert_eq!(titled[0].id, first.id);
    assert!(titled[0].has_title());
    assert_eq!(titled[0].title(), "title");
    let untitled = repo.find_by_title(None).await?;
    assert_eq!(untitled.iter().map(|s| s.id).collect::<Vec<_>>(), [second.id]);

    repo.delete_by_session_id("session-1").await?;
    assert!(repo.find_last_by_session_id("session-1").await?.is_none());
    repo.delete_by_session_id_in(vec!["session-2".to_owned()]).await?;
    assert!(repo.find().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn finds_latest_session_by_creation_time_then_id() -> toasty::Result<()> {
    let mut db = connect().await?;
    let mut repo = SessionRepository::new(db.clone());

    let first = repo.create("session-1", "/workspace", "/first", "/tmp/first.jsonl").await?;
    let second = repo.create("session-1", "/workspace", "/second", "/tmp/second.jsonl").await?;
    Session::filter(Session::fields().id().eq(second.id))
        .update()
        .created_at(Timestamp::UNIX_EPOCH)
        .exec(&mut db)
        .await?;

    let session = repo.find_last_by_session_id("session-1").await?.expect("session should exist");
    assert_eq!(session.id, first.id);

    Session::filter(Session::fields().id().eq(first.id))
        .update()
        .created_at(Timestamp::UNIX_EPOCH)
        .exec(&mut db)
        .await?;

    let session = repo.find_last_by_session_id("session-1").await?.expect("session should exist");
    assert_eq!(session.id, second.id);
    assert_eq!(session.transcript_path, "/tmp/second.jsonl");
    Ok(())
}

#[tokio::test]
async fn archiving_refreshes_the_session_update_timestamp() -> toasty::Result<()> {
    let mut db = connect().await?;
    let mut repo = SessionRepository::new(db.clone());
    let session = repo.create("session-1", "/workspace", "/", "/tmp/session-1.jsonl").await?;
    Session::filter(Session::fields().id().eq(session.id))
        .update()
        .updated_at(Timestamp::UNIX_EPOCH)
        .exec(&mut db)
        .await?;
    let cutoff = "2000-01-01T00:00:00Z".parse().expect("valid cutoff timestamp");
    let stale = repo.find_by_updated_at_less_than(cutoff).await?;
    assert_eq!(stale.iter().map(|s| s.id).collect::<Vec<_>>(), [session.id]);

    repo.update_archived_by_session_id("session-1", true).await?;

    let archived = repo.find_last_by_session_id("session-1").await?.expect("session should exist");
    assert!(archived.archived);
    assert!(repo.find_by_updated_at_less_than(cutoff).await?.is_empty());
    Ok(())
}
