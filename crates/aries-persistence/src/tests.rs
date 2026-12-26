use jiff::{Span, Timestamp, ZonedDateTime};
use toasty::Db;
use toasty_driver_sqlite::Sqlite;

use crate::{Session, Subagent, TokenAudit, TokenUsage, ToolCall, migrate};

pub async fn connect() -> toasty::Result<Db> {
    let driver = Sqlite::in_memory();
    let mut db = toasty::Db::builder()
        .models(toasty::models!(Subagent, TokenUsage, Session, ToolCall, TokenAudit))
        .build(driver)
        .await?;
    migrate(&mut db).await?;

    Ok(db)
}

pub fn past() -> Timestamp {
    Timestamp::from(&ZonedDateTime::now().saturating_sub(Span::new().days(1)))
}

pub fn future() -> Timestamp {
    Timestamp::from(&ZonedDateTime::now().saturating_add(Span::new().days(1)))
}
