use cronexpr::Error;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SchedulerError {
    #[error("failed to parse cron schedule: {0}")]
    ParseSchedule(#[source] Error),
}

impl SchedulerError {
    pub fn parse_schedule(source: Error) -> Self {
        Self::ParseSchedule(source)
    }
}
