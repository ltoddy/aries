use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use futures::StreamExt;
use regex_lite::Regex;
use rig::agent::{MultiTurnStreamItem, PromptResponse};
use rig::completion::{Message, PromptError};
use rig::message::{AssistantContent, ToolResultContent, UserContent};
use rig::providers::openai::wire::OpenAiWire;
use rig::{Agent, Model, ProviderError};
use tokio::pin;

use crate::context::compaction::CompactionFailure;

const PREAMBLE: &str = include_str!("preamble.md");
const NAME: &str = "Archivist";
const DESCRIPTION: &str = "Summarises a conversation transcript into a structured digest.";

static SUMMARY_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)<summary>(.*?)</summary>").expect("summary regex should be valid")
});

#[derive(Debug)]
pub enum CompactOutcome {
    Success((Vec<Message>, String)),
    /// 上下文超长（prompt_too_long / context_length_exceeded）——同样输入再调一次也是同错，
    /// 应立刻 trip 熔断器，不要短时间内反复浪费 token。
    PromptTooLong,
    /// 网络/超时/限流等瞬时错误——不该计入熔断器失败计数，留给上层继续重试。
    Transient(CompactionFailure),
    /// 模型有响应但内容空、或解析后空,按一次正常失败累计。
    Empty,
}

impl CompactOutcome {
    pub fn success(messages: Vec<Message>, summary: String) -> Self {
        Self::Success((messages, summary))
    }

    pub fn prompt_too_long() -> Self {
        Self::PromptTooLong
    }

    pub fn transient(error: CompactionFailure) -> Self {
        Self::Transient(error)
    }

    pub fn empty() -> Self {
        Self::Empty
    }
}

#[derive(Clone)]
pub struct CompactAgent {
    inner: Agent,
    transcript_dir: PathBuf,
}

impl CompactAgent {
    const COMPACTION_MAX_TURNS: usize = 1; // 强制单论,避免陷入循环

    pub fn new(model: Model<OpenAiWire>, transcript_dir: impl Into<PathBuf>) -> Self {
        let transcript_dir = transcript_dir.into();

        let agent = rig::agent::AgentBuilder::new(model)
            .name(NAME)
            .description(DESCRIPTION)
            .preamble(PREAMBLE)
            .default_max_turns(Self::COMPACTION_MAX_TURNS)
            .build();

        Self { inner: agent, transcript_dir }
    }

    pub fn set_model(&mut self, model: Model<OpenAiWire>) {
        self.inner.set_model(model);
    }

    pub async fn compact(&self, messages: impl AsRef<[Message]>) -> CompactOutcome {
        let messages = messages.as_ref();
        let file_path = match self.save_transcript(messages).await {
            Ok(p) => p,
            Err(e) => {
                return CompactOutcome::transient(CompactionFailure::save_transcript(e));
            },
        };

        let compressed_prompt = compress(messages);
        let stream = self.inner.prompt(compressed_prompt).stream();
        pin!(stream);

        let mut prompt_res = PromptResponse::new("", Default::default());
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(MultiTurnStreamItem::FinalResponse(res)) => prompt_res = res,
                Ok(_) => {},
                Err(err) => {
                    if let PromptError::Provider(
                        ProviderError::Provider(ref message) | ProviderError::Response(ref message),
                    ) = err
                    {
                        const PATTERNS: [&str; 6] = [
                            "prompt_too_long",
                            "context_length_exceeded",
                            "maximum context length",
                            "context length exceeded",
                            "too many tokens",
                            "input is too long",
                        ];
                        if PATTERNS.iter().any(|p| message.contains(p)) {
                            return CompactOutcome::prompt_too_long();
                        }
                    }
                    return CompactOutcome::transient(CompactionFailure::prompt(err));
                },
            }
        }

        let output = prompt_res.output();
        let summary = output.trim();
        if summary.is_empty() {
            return CompactOutcome::empty();
        }

        let compact_summary = compact_summary(summary);

        CompactOutcome::success(resume_prompt(&compact_summary, &file_path), compact_summary)
    }

    async fn save_transcript(&self, messages: &[Message]) -> io::Result<PathBuf> {
        #[rustfmt::skip]
        tokio::fs::create_dir_all(&self.transcript_dir)
            .await?;

        let now = SystemTime::now();
        let ts = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let file_path = self.transcript_dir.join(format!("transcript_{ts}.json"));

        tokio_jsonl::write_all(&file_path, messages).await.map_err(io::Error::other)?;

        Ok(file_path)
    }
}

fn resume_prompt(formatted_summary: &str, transcript_dir: impl AsRef<Path>) -> Vec<Message> {
    let transcript_dir = transcript_dir.as_ref();

    let summary = format!(
        "本次会话承接此前一段已超出上下文窗口的对话。下面是早前对话的摘要。\n\n{formatted_summary}"
    );
    let hint = format!(
        r#"如果你需要压缩前的具体细节（例如完整代码片段、错误信息或你之前生成的内容），可以读取完整 transcript：{}。请直接从中断的位置继续，不要再向用户提任何确认问题。直接续做——不要复述摘要、不要回顾刚才在做什么、不要以"我将继续"之类的开场白起头，就当中断从未发生过那样接着完成最后那项任务。"#,
        transcript_dir.display()
    );

    vec![Message::user(summary), Message::user(hint), Message::assistant("好的，继续。")]
}

/// 从模型输出中提取 `<summary>` 块内容，格式化为 "Summary:\n..."。
pub fn compact_summary(raw: impl AsRef<str>) -> String {
    let raw = raw.as_ref();
    SUMMARY_REGEX
        .captures(raw)
        .map(|caps| format!("Summary:\n{}", caps[1].trim()))
        .unwrap_or_else(|| raw.trim().to_owned())
}

fn compress(messages: &[Message]) -> String {
    let mut prompt = String::from("--- 对话开始 ---");

    for message in messages {
        let start_len = prompt.len();

        match message {
            Message::User { content } => {
                for c in content.iter() {
                    if prompt.len() > start_len {
                        prompt.push('\n');
                    }

                    match c {
                        UserContent::Text(text) => {
                            prompt.push_str(text.text());
                        },
                        UserContent::ToolResult(tool_result) => {
                            prompt.push_str(&format!("[tool result: {}]", tool_result.name));
                            for content in &tool_result.content {
                                match content {
                                    ToolResultContent::Text(text) => {
                                        prompt.push_str(text.text());
                                    },
                                    ToolResultContent::Image(_) => {
                                        prompt.push_str("[image]");
                                    },
                                    ToolResultContent::Json { value } => {
                                        prompt.push_str(&value.to_string());
                                    },
                                }
                            }
                        },
                        UserContent::Image(_) => {
                            prompt.push_str("[image]");
                        },
                        UserContent::Audio(_) => {
                            prompt.push_str("[audio]");
                        },
                        UserContent::Video(_) => {
                            prompt.push_str("[video]");
                        },
                        UserContent::Document(_) => {
                            prompt.push_str("[document]");
                        },
                    }
                }
            },
            Message::Assistant(message) => {
                for c in message.content.iter() {
                    if prompt.len() > start_len {
                        prompt.push('\n');
                    }

                    match c {
                        AssistantContent::Text(text) => {
                            prompt.push_str(text.text());
                        },
                        AssistantContent::ToolCall(tool_call) => {
                            prompt.push_str(&format!("[tool call: {}]", tool_call.function.name));
                        },
                        AssistantContent::Reasoning(reasoning) => {
                            prompt.push_str(&reasoning.text);
                        },
                        AssistantContent::Image(_) => {
                            prompt.push_str("[image]");
                        },
                        AssistantContent::Opaque(_) => {},
                        _ => {},
                    }
                }
            },
            Message::System { content: _ } => {},
        }

        if prompt.len() > start_len {
            prompt.insert_str(start_len, "\n\n");
        }
    }

    prompt.push_str("\n\n--- 对话结束 ---\n\n");
    prompt.push_str("请基于上面的对话生成摘要，严格遵循 <analysis>/<summary> 双标签结构。");
    prompt
}
