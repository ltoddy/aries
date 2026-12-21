use std::path::PathBuf;

use aries_persistence::TokenUsageRepository;
use rig::agent::{AgentHook, HookAction, HookContext, ModelTurnFinished, RetryRequest};
use toasty::Db;

#[derive(Clone)]
pub struct TokenUsageHook {
    cwd: PathBuf,
    provider: String,
    model: String,
    token_usage_repo: TokenUsageRepository,
}

impl TokenUsageHook {
    pub fn new(
        cwd: impl Into<PathBuf>,
        provider: impl Into<String>,
        model: impl Into<String>,
        db: Db,
    ) -> Self {
        let cwd = cwd.into();
        let provider = provider.into();
        let model = model.into();
        let token_usage_repo = TokenUsageRepository::new(db);

        Self { cwd, provider, model, token_usage_repo }
    }
}

impl AgentHook for TokenUsageHook {
    fn name(&self) -> Option<String> {
        Some(String::from("TokenUsageHook"))
    }

    async fn on_model_turn_finished(
        &self,
        _ctx: &HookContext,
        event: ModelTurnFinished<'_>,
    ) -> HookAction<RetryRequest> {
        let cwd = self.cwd.display().to_string();
        let provider = self.provider.clone();
        let model = self.model.clone();
        let mut repo = self.token_usage_repo.clone();

        let input_tokens = event.usage.input_tokens.unwrap_or(0);
        let output_tokens = event.usage.output_tokens.unwrap_or(0);
        let total_tokens = event.usage.total_tokens.unwrap_or(0);
        let cached_input_tokens = event.usage.cached_input_tokens.unwrap_or(0);
        let reasoning_tokens = event.usage.reasoning_tokens.unwrap_or(0);

        let mut input_cost = 0.0_f64;
        let mut output_cost = 0.0_f64;
        let mut cache_read_cost = 0.0_f64;
        let mut cache_write_cost = 0.0_f64;
        let mut total_cost = 0.0_f64;
        if let Some(cost) = event.usage.cost {
            input_cost = cost.input.unwrap_or(0.0_f64);
            output_cost = cost.output.unwrap_or(0.0_f64);
            cache_read_cost = cost.cache_read.unwrap_or(0.0_f64);
            cache_write_cost = cost.cache_write.unwrap_or(0.0_f64);
            total_cost = cost.total;
        }

        tokio::task::spawn(async move {
            let _ = repo
                .create(
                    cwd,
                    provider,
                    model,
                    input_tokens,
                    output_tokens,
                    total_tokens,
                    cached_input_tokens,
                    reasoning_tokens,
                    input_cost,
                    output_cost,
                    cache_read_cost,
                    cache_write_cost,
                    total_cost,
                )
                .await;
        });

        HookAction::Continue
    }
}
