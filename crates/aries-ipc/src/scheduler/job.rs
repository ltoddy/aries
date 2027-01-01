use std::future::Future;
use std::pin::Pin;

use cronexpr::Crontab;
use jiff::Timestamp;

use crate::scheduler::SchedulerError;

type JobFuture = Pin<Box<dyn Future<Output = ()> + Send>>;
type JobRun = Box<dyn FnMut() -> JobFuture + Send>;

pub struct Job {
    schedule: String,
    crontab: Crontab,
    next_tick: Option<Timestamp>,
    run: JobRun,
}

impl Job {
    pub fn new_async<F, Fut>(schedule: &str, mut run: F) -> Result<Self, SchedulerError>
    where
        F: FnMut() -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let crontab = cronexpr::parse_crontab(schedule).map_err(SchedulerError::parse_schedule)?;
        let next_tick = crontab.find_next(Timestamp::now()).ok().map(|zoned| zoned.timestamp());

        Ok(Self {
            schedule: schedule.to_string(),
            crontab,
            next_tick,
            run: Box::new(move || Box::pin(run())),
        })
    }

    pub fn tick(&mut self, now: Timestamp) {
        if !self.is_due(now) {
            return;
        }

        self.next_tick = self.crontab.find_next(now).ok().map(|zoned| zoned.timestamp());
        if self.next_tick.is_none() {
            tracing::info!(schedule = %self.schedule, "scheduled job has no further occurrences");
        }

        tokio::spawn((self.run)());
    }

    fn is_due(&self, now: Timestamp) -> bool {
        self.next_tick.is_some_and(|next_tick| now >= next_tick)
    }
}
