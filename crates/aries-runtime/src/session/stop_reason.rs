use rig::agent::PromptResponse;

pub enum StopReason {
    EndTurn(Box<PromptResponse>),
    MaxTokens,
    MaxTurnRequests { max_turns: usize },
    // TODO 目前还没有做关于执行命令的拒绝.
    Refusal,
    Cancelled,
}

impl StopReason {
    pub fn end_turn(response: PromptResponse) -> Self {
        Self::EndTurn(Box::new(response))
    }

    pub fn max_tokens() -> Self {
        Self::MaxTokens
    }

    pub fn max_turn_requests(max_turns: usize) -> Self {
        Self::MaxTurnRequests { max_turns }
    }

    pub fn refusal() -> Self {
        Self::Refusal
    }

    pub fn cancelled() -> Self {
        Self::Cancelled
    }
}
