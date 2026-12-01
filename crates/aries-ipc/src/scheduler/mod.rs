use toasty::Db;
use tokio_cron_scheduler::{JobScheduler, JobSchedulerError};

mod compact_token_usage;

pub struct Scheduler {
    #[expect(dead_code, reason = "keeps the scheduled jobs running")]
    inner: JobScheduler,
}

impl Scheduler {
    pub async fn start(db: Db) -> Result<Self, JobSchedulerError> {
        let scheduler = JobScheduler::new().await?;
        let job = compact_token_usage::job(db)?;

        scheduler.add(job).await?;
        scheduler.start().await?;
        tracing::info!("Aries IPC job scheduler started");

        Ok(Self { inner: scheduler })
    }
}
