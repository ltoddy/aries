mod compact_token_usage;
mod error;
mod job;

use std::time::Duration;

use jiff::Timestamp;
use toasty::Db;
use tokio::task::JoinHandle;

pub use crate::scheduler::error::SchedulerError;
pub use crate::scheduler::job::Job;

const TICK_INTERVAL: Duration = Duration::from_millis(500);

pub struct Scheduler {
    ticker: JoinHandle<()>,
}

impl Scheduler {
    pub fn start(db: Db) -> Result<Self, SchedulerError> {
        let jobs = vec![compact_token_usage::job(db)?];
        let ticker = tokio::spawn(Self::run(jobs));
        tracing::info!("Aries IPC job scheduler started");

        Ok(Self { ticker })
    }

    async fn run(mut jobs: Vec<Job>) {
        loop {
            tokio::time::sleep(TICK_INTERVAL).await;
            let now = Timestamp::now();
            for job in &mut jobs {
                job.tick(now);
            }
        }
    }
}

impl Drop for Scheduler {
    fn drop(&mut self) {
        self.ticker.abort();
    }
}
