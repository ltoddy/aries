use aries_persistence::{TokenUsage, TokenUsageRepository};
use itertools::Itertools;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use toasty::Db;
use tokio_cron_scheduler::{Job, JobSchedulerError};

const COMPACT_CRON: &str = "0 0 */3 * * *";

pub fn job(db: Db) -> Result<Job, JobSchedulerError> {
    Job::new_async(COMPACT_CRON, move |_, _| {
        let db = db.clone();

        Box::pin(async move {
            let result: toasty::Result<()> = async move {
                let mut repository = TokenUsageRepository::new(db);
                let timezone = TimeZone::system();
                let today = Timestamp::now().to_zoned_datetime(timezone.clone()).date();
                let cutoff = timezone.to_timestamp(today.at(0, 0, 0, 0)).map_err(|err| {
                    toasty::Error::from_args(format_args!(
                        "failed to calculate start of day: {err}"
                    ))
                })?;

                let groups = repository
                    .find_by_created_at_less_than(cutoff)
                    .await?
                    .into_iter()
                    .into_group_map_by(TokenUsage::unique);

                for mut group in groups.into_values() {
                    if group.len() < 2 {
                        continue;
                    }

                    group.sort_by_key(|record| record.id);
                    let mut keep = group.remove(0);

                    let mut ids = Vec::new();
                    for record in group {
                        ids.push(record.id);
                        keep = keep + record;
                    }

                    repository.update_by_id(&keep).await?;
                    repository.delete_by_id_in(ids).await?;
                }

                Ok(())
            }
            .await;

            if let Err(err) = result {
                tracing::warn!(%err, "failed to compact token usage");
            }
        })
    })
}
