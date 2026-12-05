use agent_client_protocol::v1::schema::SessionId;
use gpui_kit::base::SelectableText;
use gpui_kit::component::dialog::DialogButtonProps;
use gpui_kit::component::{ActiveTheme, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::copy::copy_button;
use crate::i18n::session as text;
use crate::ipc::Ipc;
use crate::workspace::SessionView;

pub struct SystemPrompt {
    loading: bool,
    unavailable: Option<SessionId>,
    task: Option<Task<()>>,
}

impl SystemPrompt {
    pub fn new() -> Self {
        Self { loading: false, unavailable: None, task: None }
    }

    pub fn is_available(&self, session_id: &SessionId) -> bool {
        self.unavailable.as_ref() != Some(session_id)
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    fn begin(&mut self) {
        self.loading = true;
        self.task = None;
    }

    fn ready(&mut self) {
        self.loading = false;
    }

    fn fail(&mut self, session_id: SessionId) {
        self.loading = false;
        self.unavailable = Some(session_id);
    }

    fn track(&mut self, task: Task<()>) {
        self.task = Some(task);
    }
}

impl SessionView {
    pub fn system_prompt(&self) -> &SystemPrompt {
        &self.system_prompt
    }

    pub fn system_prompt_available(&self) -> bool {
        self.execution().loading_id().is_none()
            && self.execution().session_id().is_some_and(|id| self.system_prompt.is_available(id))
    }

    pub fn open_system_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.system_prompt_available() || self.system_prompt.is_loading() {
            return;
        }
        let Some(session_id) = self.execution().session_id().cloned() else {
            return;
        };
        let requested_tab = self
            .tab_host()
            .and_then(|host| host.upgrade())
            .and_then(|host| host.read(cx).active_id());
        self.system_prompt.begin();
        let client = cx.global::<Ipc>().client();
        let requested = session_id.clone();
        let background = cx
            .background_executor()
            .spawn(async move { client.get_session_system_prompt(requested.to_string()) });
        let task = cx.spawn_in(window, async move |this, cx| {
            let result = background.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.system_prompt.ready();
                cx.notify();
                if this.execution().session_id() != Some(&session_id)
                    || this.execution().loading_id().is_some()
                    || this.tab_host().is_some_and(|host| {
                        host.upgrade().is_none_or(|host| {
                            let host = host.read(cx);
                            host.active_id() != requested_tab
                                || !host.is_active_session(&cx.weak_entity())
                        })
                    })
                {
                    return;
                }
                match result {
                    Ok(response) if !response.system_prompt.trim().is_empty() => {
                        if !window.has_active_dialog(cx) {
                            this.show_system_prompt(
                                SharedString::from(response.system_prompt),
                                window,
                                cx,
                            );
                        }
                    },
                    Ok(_) => {
                        tracing::debug!("会话系统提示词为空");
                        this.system_prompt.fail(session_id);
                    },
                    Err(error) => {
                        tracing::debug!(%error, "无法读取会话系统提示词");
                        this.system_prompt.fail(session_id);
                    },
                }
            });
        });
        self.system_prompt.track(task);
        cx.notify();
    }

    fn show_system_prompt(
        &mut self,
        prompt: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entity_id = cx.entity_id();
        window.open_dialog(cx, move |dialog, _, cx| {
            let prompt = prompt.clone();
            dialog
                .title(text::system_prompt())
                .centered()
                .width(cx.theme().font_size * 68.)
                .button_props(DialogButtonProps::default().ok_text(text::close()))
                .content(move |content, window, cx| {
                    content.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().flex().items_center().justify_end().child(copy_button(
                                "system-prompt:copy",
                                prompt.clone(),
                                text::copy_system_prompt(),
                            )))
                            .child(
                                div()
                                    .id("system-prompt-content")
                                    .w_full()
                                    .min_w_0()
                                    .max_h(
                                        (window.viewport_size().height * 0.72)
                                            .min(cx.theme().font_size * 42.),
                                    )
                                    .overflow_y_scroll()
                                    .rounded_md()
                                    .bg(cx.theme().muted)
                                    .p_3()
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .text_xs()
                                            .font_family(cx.theme().mono_font_family.clone())
                                            .child(SelectableText::new(
                                                ("system-prompt-text", entity_id),
                                                prompt.clone(),
                                            )),
                                    ),
                            ),
                    )
                })
        });
    }
}
