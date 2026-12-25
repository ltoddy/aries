use crate::workspace::session::execution::*;

impl Execution {
    pub fn send(
        &mut self,
        ui: &mut SessionParts<'_>,
        window: &mut Window,
        cx: &mut Context<SessionView>,
    ) {
        if !self.can_send(ui, cx) {
            return;
        }
        let Some(session_id) = self.session_id.clone() else {
            return;
        };
        if self.conversation.is_busy() || self.prompt_queue().is_some() {
            if !self
                .prompt_queues
                .entry(session_id.clone())
                .or_default()
                .push(ui.composer.draft(cx))
            {
                return;
            }
            ui.composer.clear(window, cx);
            self.drafts.remove(&session_id);
            if !self.conversation.is_busy() {
                self.send_prompt_queue(ui, window, cx);
            }
        } else {
            let index = self.conversation.messages().len();
            let input = ui.composer.input().read(cx);
            let source = (!cx.reduce_motion() && !input.value().trim().is_empty())
                .then(|| input.text_bounds())
                .flatten();
            if self.send_content(ui, session_id.clone(), ui.composer.content(cx), window, cx) {
                if let Some(source) = source {
                    ui.timeline.animate_send(index, source, cx);
                }
                ui.composer.clear(window, cx);
                self.drafts.remove(&session_id);
            }
        }
        cx.notify();
    }

    fn send_content(
        &mut self,
        ui: &mut SessionParts<'_>,
        session_id: SessionId,
        content: Vec<ContentBlock>,
        window: &mut Window,
        cx: &mut Context<SessionView>,
    ) -> bool {
        if !self.conversation.begin_turn(&session_id, &content) {
            return false;
        }
        ui.timeline.expand_new_user_message(self.conversation.messages().len() - 1);
        self.conversation.clear_plan();
        if self.bridge.is_none() {
            self.connect(ui, window, cx);
        }
        let sent = self
            .bridge
            .as_ref()
            .is_some_and(|bridge| bridge.send(Command::prompt(session_id, content)).is_ok());
        if !sent {
            self.apply_event(ui, Event::Disconnected(text::send_failed().into()), window, cx);
        }
        ui.timeline.list().set_follow_mode(FollowMode::Tail);
        cx.notify();
        sent
    }

    pub fn prompt_queue(&self) -> Option<&PromptQueue> {
        self.session_id.as_ref().and_then(|id| self.prompt_queues.get(id))
    }

    pub fn is_prompt_queue_full(&self) -> bool {
        self.prompt_queue().is_some_and(PromptQueue::is_full)
    }

    pub fn with_prompt_queue(&mut self, operation: impl FnOnce(&mut PromptQueue)) {
        if let Some(id) = &self.session_id
            && let Some(queue) = self.prompt_queues.get_mut(id)
        {
            operation(queue);
            if queue.is_empty() {
                self.prompt_queues.remove(id);
            }
        }
    }

    pub fn send_prompt_queue(
        &mut self,
        ui: &mut SessionParts<'_>,
        window: &mut Window,
        cx: &mut Context<SessionView>,
    ) -> bool {
        if self.conversation.is_busy()
            || !self.is_prompt_available(
                (ui.deletion.is_busy() || ui.management_pending) || ui.configuration.is_pending(),
            )
        {
            return false;
        }
        let Some(id) = self.session_id.clone() else {
            return false;
        };
        let Some(queue) = self.prompt_queue() else {
            return false;
        };
        let Some((prompt_id, content)) = queue.next_prompt() else {
            return false;
        };
        let index = self.conversation.messages().len();
        let source = if !cx.reduce_motion()
            && ui.composer.input().read(cx).focus_handle(cx).is_rendered(window)
        {
            queue.send_source()
        } else {
            None
        };
        let sent = self.send_content(ui, id, content, window, cx);
        if sent {
            if let Some(source) = source {
                ui.timeline.animate_send(index, source, cx);
            }
            self.with_prompt_queue(|queue| {
                let _ = queue.remove(prompt_id);
                queue.resume();
            });
        }
        cx.notify();
        sent
    }

    pub fn is_prompt_available(&self, blocked: bool) -> bool {
        self.session_id.is_some()
            && !blocked
            && !self.disconnected
            && !self.stopping
            && self.loading_session.is_none()
            && !self.creating_session
            && !self.choosing_directory
    }

    pub fn is_idle(&self, blocked: bool) -> bool {
        !blocked
            && !self.conversation.is_busy()
            && self.loading_session.is_none()
            && !self.creating_session
            && !self.choosing_directory
    }
    pub fn is_session_idle(&self, ui: &SessionParts<'_>) -> bool {
        self.is_idle(
            (ui.deletion.is_busy() || ui.management_pending)
                || ui.configuration.is_pending()
                || ui.composer.is_loading(),
        )
    }
    pub fn can_start_new_chat_in(&self, blocked: bool, separate_tab: bool) -> bool {
        if blocked || self.creating_session || self.choosing_directory {
            return false;
        }
        separate_tab || (self.loading_session.is_none() && !self.conversation.is_busy())
    }
    pub fn can_send(&self, ui: &SessionParts<'_>, cx: &App) -> bool {
        self.is_prompt_available(
            (ui.deletion.is_busy() || ui.management_pending)
                || ui.configuration.is_pending()
                || ui.composer.is_loading(),
        ) && !self.is_prompt_queue_full()
            && ui.composer.has_content(cx)
    }
    pub fn supports_load(&self) -> bool {
        self.load_supported
    }
    pub fn save_draft(&mut self, ui: &SessionParts<'_>, cx: &App) {
        if let Some(id) = &self.session_id {
            let draft = ui.composer.draft(cx);
            if draft.is_empty() {
                self.drafts.remove(id);
            } else {
                self.drafts.insert(id.clone(), draft);
            }
        }
    }

    pub fn stop(
        &mut self,
        ui: &mut SessionParts<'_>,
        window: &mut Window,
        cx: &mut Context<SessionView>,
    ) {
        if !self.conversation.is_busy() || self.stopping {
            return;
        }
        self.dismiss_permissions();
        self.with_prompt_queue(PromptQueue::pause);
        if self.bridge.as_ref().is_some_and(|bridge| bridge.send(Command::cancel()).is_ok()) {
            self.stopping = true;
        } else {
            self.apply_event(ui, Event::Disconnected(text::connection_closed().into()), window, cx);
        }
        cx.notify();
    }
}
