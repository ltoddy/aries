use agent_client_protocol::v1::schema::SessionId;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::progress::ProgressCircle;
use gpui_kit::component::speech::{SpeechButton, SpeechError, SpeechEvent, SpeechState};
use gpui_kit::component::{Disableable, Sizable, h_flex};
use gpui_kit::*;

use crate::error::report;
use crate::sensevoice;
use crate::sensevoice::installation::{Installation, Status};
use crate::workspace::SessionView;

#[derive(IntoElement)]
pub struct DictationButton {
    view: WeakEntity<SessionView>,
    session: SessionId,
}

impl DictationButton {
    pub fn new(view: WeakEntity<SessionView>, session: SessionId) -> Self {
        Self { view, session }
    }

    fn handle_event(&self, event: &SpeechEvent, window: &mut Window, cx: &mut App) {
        let Some(view) = self.view.upgrade() else { return };
        let session = view.read(cx);
        if session.execution().session_id() != Some(&self.session) || !session.commands_available()
        {
            return;
        }
        match event {
            SpeechEvent::Final(text) if !text.trim().is_empty() => {
                let input = session.input().clone();
                input.update(cx, |input, cx| input.replace_text_in_range(None, text, window, cx));
            },
            SpeechEvent::Error(error) => {
                let title = match error {
                    SpeechError::PermissionDenied => {
                        "请在系统设置的「隐私与安全性」中允许使用麦克风"
                    },
                    SpeechError::NoInputDevice => "未找到麦克风，请连接输入设备后再试",
                    _ => "本机听写失败",
                };
                report(title, error, window, cx);
            },
            _ => {},
        }
    }
}

impl RenderOnce for DictationButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let installation = cx.global::<Installation>();
        let download = || {
            Button::new("download-sensevoice")
                .small()
                .ghost()
                .on_click(|_, _, cx| Installation::download(cx))
        };
        let model = match installation.status() {
            Status::Checking => {
                return Button::new("check-sensevoice")
                    .small()
                    .ghost()
                    .disabled(true)
                    .label("正在检查语音模型")
                    .into_any_element();
            },
            Status::Missing => {
                return download()
                    .label("下载语音模型")
                    .tooltip("从 Hugging Face 下载中英文离线听写模型（253 MB）")
                    .into_any_element();
            },
            Status::Failed(reason) => {
                return download()
                    .label("重新下载语音模型")
                    .tooltip(reason.clone())
                    .into_any_element();
            },
            Status::Downloading(percent) => {
                return h_flex()
                    .gap_1()
                    .text_sm()
                    .child(
                        ProgressCircle::new("sensevoice-progress")
                            .small()
                            .value(f32::from(*percent))
                            .accessibility_label("语音模型下载进度"),
                    )
                    .child(format!("下载中 {percent}%"))
                    .into_any_element();
            },
            Status::Ready(path) => path.clone(),
        };
        let id =
            SharedString::from(format!("dictation:{}:{}", self.view.entity_id(), self.session));
        let state = window.use_keyed_state(id, cx, |window, cx| {
            cx.subscribe_in(&cx.entity(), window, move |_, _, event, window, cx| {
                self.handle_event(event, window, cx);
            })
            .detach();
            SpeechState::new(cx)
                .system_fallback(false)
                .recognizer(sensevoice::recognizer(cx.weak_entity(), model))
                .stop_timeout(sensevoice::STOP_TIMEOUT)
        });
        SpeechButton::new(&state).small().into_any_element()
    }
}
