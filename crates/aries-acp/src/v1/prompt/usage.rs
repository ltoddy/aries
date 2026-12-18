use agent_client_protocol::v1::schema;
use rig::completion::Usage;

pub fn into_acp_usage(usage: Usage) -> schema::Usage {
    let total_tokens = usage.total_tokens.unwrap_or(0);
    let input_tokens = usage.input_tokens.unwrap_or(0);
    let output_tokens = usage.output_tokens.unwrap_or(0);
    let thought_tokens = usage.reasoning_tokens.unwrap_or(0);
    let cached_read_tokens = usage.cached_input_tokens.unwrap_or(0);
    let cached_write_tokens = usage.cache_creation_input_tokens.unwrap_or(0);

    schema::Usage::new(total_tokens, input_tokens, output_tokens)
        .thought_tokens(thought_tokens)
        .cached_read_tokens(cached_read_tokens)
        .cached_write_tokens(cached_write_tokens)
}
