use std::collections::BTreeMap;

use aries_proto::DailyUsage;
use jiff::civil::Date;
use thiserror::Error;

use crate::i18n::workspace as text;
use crate::ipc::{Client, IpcError};

pub struct UsageData {
    days: BTreeMap<Date, u64>,
}

impl UsageData {
    fn from_daily_usages(
        usages: impl IntoIterator<Item = DailyUsage>,
    ) -> Result<Self, LoadUsageError> {
        let mut days: BTreeMap<Date, u64> = BTreeMap::new();
        for usage in usages {
            let (Some(date), Some(tokens)) = (usage.date, usage.token_usage) else {
                continue;
            };
            let date = Date::new(date.year as i16, date.month as i8, date.day as i8)
                .map_err(LoadUsageError::invalid_date)?;
            let tokens = if tokens.total_tokens == 0 {
                tokens.input_tokens.saturating_add(tokens.output_tokens)
            } else {
                tokens.total_tokens
            };
            let total = days.entry(date).or_default();
            *total = total.saturating_add(tokens);
        }
        Ok(Self { days })
    }

    pub fn days(&self) -> &BTreeMap<Date, u64> {
        &self.days
    }
}

#[derive(Debug, Error)]
pub enum LoadUsageError {
    #[error("{}", text::query_usage_failed())]
    Query { source: IpcError },
    #[error("{}", text::invalid_usage_date())]
    InvalidDate { source: jiff::Error },
}

impl LoadUsageError {
    fn query(source: IpcError) -> Self {
        Self::Query { source }
    }

    fn invalid_date(source: jiff::Error) -> Self {
        Self::InvalidDate { source }
    }
}

pub fn load_usage(client: &Client) -> Result<UsageData, LoadUsageError> {
    let response = client.list_token_usages().map_err(LoadUsageError::query)?;
    UsageData::from_daily_usages(response.daily_usages)
}
