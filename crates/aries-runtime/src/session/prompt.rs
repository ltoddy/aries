use std::collections::VecDeque;

use aries_communicate::AgentEvent;
use aries_extension::hook::HookDecision;
use aries_extension::hook::input::{
    StopFailureHookInput, StopHookInput, UserPromptSubmitHookInput,
};
use jiff::ZonedDateTime;
use rig::agent::PromptResponse;
use rig::completion::{Message, PromptError, Usage};
use rig::message::UserContent;
use tokio::pin;
use tokio_util::sync::CancellationToken;

use crate::agent::{AriesError, AriesResult};
use crate::memory::MemoryRetriever;
use crate::session::agents::TitleAgent;
use crate::session::{
    Session, SlashCommandOutcome, SlashExecutor, StopReason, message_to_simple_text,
    system_reminder, system_reminders,
};

impl Session {
    pub async fn prompt<F, Fut>(
        &mut self,
        mut prompt: Vec<UserContent>,
        callback: F,
        cancel_token: CancellationToken,
    ) -> AriesResult<StopReason>
    where
        F: FnMut(AgentEvent) -> Fut,
        Fut: Future<Output = ()>,
    {
        self.amount_prompts += 1;

        if let Some(UserContent::Text(text)) = prompt.first()
            && let Some(input) = text.text.trim().strip_prefix("/")
        {
            let outcome = self.try_execute_slash_command(input).await;
            match outcome {
                SlashCommandOutcome::PassThrough => {},
                SlashCommandOutcome::ReplacePrompt(replacement) => {
                    prompt = vec![UserContent::text(replacement.trim_start())];
                },
                SlashCommandOutcome::SkipPrompt => {
                    let resp = PromptResponse::new("", Usage::default());
                    return Ok(StopReason::end_turn(resp));
                },
                SlashCommandOutcome::CompactionFailed(err) => {
                    return Err(AriesError::compaction(err));
                },
            }
        }

        let user_input = message_to_simple_text(&prompt);
        let hook_context = self.fire_user_prompt_submit(&user_input).await?;
        self.compactor.pre_compact(&prompt).await;

        let context = self.recall_context(&user_input).await;
        let mut history = self.chat_context.history().await;
        history.extend(system_reminders(hook_context));
        if let Some(reminder) = context {
            history.push(system_reminder(reminder));
        }

        self.async_update_session_title(prompt.clone(), history.clone()).await;

        // TODO 代码需要优化设计

        let outcome = self.loops(prompt, history, callback, cancel_token).await;
        match outcome {
            Err(err) => {
                self.fire_stop_failure(err.to_string()).await;
                Err(AriesError::streaming(err))
            },
            Ok(StopReason::EndTurn(prompt_res)) => {
                self.fire_stop(prompt_res.output()).await;
                if let Some(completion) = prompt_res.completion_calls.last() {
                    self.compactor.post_compact(completion.usage).await;
                }
                Ok(StopReason::EndTurn(prompt_res))
            },
            Ok(other) => Ok(other),
        }
    }

    #[allow(clippy::result_large_err)]
    async fn loops<F, Fut>(
        &mut self,
        prompt: Vec<UserContent>,
        history: Vec<Message>,
        mut callback: F,
        cancel_token: CancellationToken,
    ) -> Result<StopReason, PromptError>
    where
        F: FnMut(AgentEvent) -> Fut,
        Fut: Future<Output = ()>,
    {
        let future = self.agent.prompt(prompt, history);
        pin!(future);
        let mut prompt_res = Ok(PromptResponse::new("", Default::default()));
        let mut cancelled = false;
        loop {
            tokio::select! {
                biased;
                _ = cancel_token.cancelled() => {
                    cancelled = true;
                    break;
                }
                event = self.receiver.recv() => {
                    if let Some(event) = event {
                        callback(event).await;
                    }
                }
                res = &mut future => {
                    prompt_res = res;
                    break;
                }
            }
        }
        while let Ok(event) = self.receiver.try_recv() {
            callback(event).await;
        }
        if cancelled {
            return Ok(StopReason::cancelled());
        }

        match prompt_res {
            Ok(res) => Ok(StopReason::end_turn(res)),
            Err(err) => match err {
                PromptError::MaxTurns { max_turns, chat_history: _, prompt: _ } => {
                    Ok(StopReason::max_turn_requests(max_turns))
                },
                PromptError::Cancelled { chat_history: _, reason: _ } => {
                    Ok(StopReason::cancelled())
                },
                _ => Err(err),
            },
        }
    }

    async fn async_update_session_title(
        &self,
        prompt: Vec<UserContent>,
        history: impl IntoIterator<Item = impl Into<Message>> + Send + 'static,
    ) {
        if !matches!(self.amount_prompts, 1 | 2 | 4 | 8 | 16 | 32 | 64 | 128) {
            return;
        }

        let notifier = self.notifier.clone();
        let state = self.state.clone();
        let session_id = state.session_id();
        let db = self.db.clone();
        let mut session_repo = self.session_repo.clone();

        tokio::spawn(async move {
            let agent = TitleAgent::new(state, db);
            if let Some(title) = agent.title(prompt, history).await {
                let _ = session_repo.update_title_by_session_id(session_id, &title).await;

                let now = ZonedDateTime::now();
                notifier.send_session_info_update(&title, now.to_string());
            }
        });
    }

    async fn fire_user_prompt_submit(
        &self,
        prompt: impl Into<String>,
    ) -> crate::agent::AriesResult<VecDeque<String>> {
        let input =
            UserPromptSubmitHookInput::new(self.state.session_id(), self.state.cwd(), prompt)
                .transcript_dir(self.state.transcript_dir());
        match self.hooks_executor.fire_user_prompt_submit(input).await {
            HookDecision::Terminate { reason } => {
                Err(crate::agent::AriesError::hook_terminated(reason))
            },
            HookDecision::Continue { contexts } => Ok(contexts),
        }
    }

    async fn fire_stop_failure(&self, error: impl Into<String>) {
        let error = error.into();
        let input = StopFailureHookInput::new(self.state.session_id(), self.state.cwd(), &error)
            .transcript_dir(self.state.transcript_dir())
            .error_details(&error);

        self.hooks_executor.fire_stop_failure(input).await;
    }

    async fn fire_stop(&self, assistant_output: impl Into<String>) {
        let input = StopHookInput::new(self.state.session_id(), self.state.cwd(), false)
            .last_assistant_message(assistant_output);
        if let HookDecision::Continue { contexts } = self.hooks_executor.fire_stop(input).await {
            self.chat_context.append(&system_reminders(contexts)).await;
        }
    }

    async fn try_execute_slash_command(&mut self, input: impl AsRef<str>) -> SlashCommandOutcome {
        let executor = SlashExecutor::new(&self.extensions.commands, &self.extensions.skills);
        executor.execute(input, &mut self.compactor).await
    }

    async fn recall_context(&self, query: impl AsRef<str>) -> Option<String> {
        let query = query.as_ref();
        let memories = self.memory_store.scan().await;
        let retriever = MemoryRetriever::new(self.state.model(), self.state.cwd(), self.db.clone());
        let retrieved = retriever.retrieve(query, &memories).await;

        let mut blocks = Vec::<String>::with_capacity(retrieved.len());
        for file_name in retrieved {
            if let Some(body) = self.memory_store.read_memory(&file_name).await {
                blocks.push(format!("## {file_name}\n\n{body}"));
            }
        }

        if blocks.is_empty() {
            return None;
        }
        Some(format!(
            "以下是与当前对话相关的历史记忆（自动召回，用户不可见）：\n\n{}",
            blocks.join("\n\n")
        ))
    }
}
