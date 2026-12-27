use std::sync::Arc;

use aries_settings::{ModelConfig, Provider, Setting, SettingLoader};
use gpui_kit::component::input::InputEvent;
use gpui_kit::*;
use tokio::runtime::Handle;
use tokio::sync::Mutex;

use self::persistence::{ModelChange, load_setting, persist_model_change};
use crate::i18n::settings as text;
use crate::model_form::ModelForm;

mod persistence;
mod render;

type ModelFeedback = Result<text::Message, text::Message>;

pub struct ModelSettings {
    loader: Arc<Mutex<SettingLoader>>,
    runtime: Handle,
    setting: Option<Setting>,
    draft: Option<ModelDraft>,
    progress: Option<text::Message>,
    feedback: Option<ModelFeedback>,
    focus: Option<PageFocus>,
}

struct PageFocus {
    page: FocusHandle,
    add: FocusHandle,
}

impl PageFocus {
    fn new(cx: &App) -> Self {
        Self { page: cx.focus_handle(), add: cx.focus_handle().tab_stop(true) }
    }
}

struct ModelDraft {
    original: Option<Arc<ModelConfig>>,
    form: Entity<ModelForm>,
    _submit: Vec<Subscription>,
}

impl ModelDraft {
    fn new(
        existing: Option<&ModelConfig>,
        runtime: &Handle,
        window: &mut Window,
        cx: &mut Context<ModelSettings>,
    ) -> Self {
        let form = cx.new(|cx| ModelForm::new(existing, runtime.clone(), window, cx));
        let submit = form
            .read(cx)
            .inputs()
            .iter()
            .map(|input| {
                cx.subscribe_in(input, window, |_, _, event, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        cx.defer_in(window, ModelSettings::save_draft);
                    }
                })
            })
            .collect();
        let original = existing.cloned().map(Arc::new);
        Self { original, form, _submit: submit }
    }
}

impl ModelSettings {
    pub fn new(loader: Arc<Mutex<SettingLoader>>, runtime: Handle) -> Self {
        Self {
            loader,
            runtime,
            setting: None,
            draft: None,
            progress: None,
            feedback: None,
            focus: None,
        }
    }

    pub fn open(&mut self, cx: &mut Context<Self>) {
        if self.progress.is_some() || self.draft.is_some() {
            return;
        }
        self.focus.get_or_insert_with(|| PageFocus::new(cx));
        self.progress = Some(text::loading_models);
        self.feedback = None;
        cx.notify();
        let loader = self.loader.clone();
        let load = self.runtime.spawn(async move {
            let loader = loader.lock().await;
            load_setting(&loader).await
        });
        cx.spawn(async move |view, cx| {
            let result = load.await.unwrap_or(Err(text::load_interrupted));
            let _ = view.update(cx, |this, cx| {
                this.progress = None;
                match result {
                    Ok(setting) => this.setting = Some(setting),
                    Err(message) => {
                        this.setting = None;
                        this.feedback = Some(Err(message));
                    },
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn editable_setting(&self) -> Option<&Setting> {
        self.setting.as_ref().filter(|_| self.progress.is_none() && self.draft.is_none())
    }

    fn open_draft(
        &mut self,
        key: Option<(&Provider, &str)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(setting) = self.editable_setting() else {
            return;
        };
        let existing = match key {
            Some((provider, model)) => {
                let Some(config) = setting.model(provider, model) else { return };
                Some(config)
            },
            None => None,
        };
        let draft = ModelDraft::new(existing, &self.runtime, window, cx);
        let form_id = draft.form.entity_id();
        self.draft = Some(draft);
        self.feedback = None;
        cx.on_next_frame(window, move |this, window, cx| {
            if let Some(draft) = &this.draft
                && draft.form.entity_id() == form_id
            {
                let [endpoint, ..] = draft.form.read(cx).inputs();
                endpoint.update(cx, |input, cx| input.focus(window, cx));
            }
        });
        cx.notify();
    }

    fn cancel_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.progress.is_some() || self.draft.is_none() {
            return;
        }
        self.draft = None;
        self.feedback = None;
        self.focus_add(window, cx);
        cx.notify();
    }

    fn focus_add(&self, window: &mut Window, cx: &mut App) {
        if let Some(focus) = &self.focus {
            focus.add.focus(window, cx);
        }
    }

    fn save_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.progress.is_some() {
            return;
        }
        let Some(draft) = &self.draft else {
            return;
        };
        match draft.form.read(cx).draft(cx) {
            Ok(config) => {
                self.persist(ModelChange::save(draft.original.clone(), config), window, cx);
            },
            Err(message) => {
                self.feedback = Some(Err(message));
                cx.notify();
            },
        }
    }

    fn set_default(
        &mut self,
        provider: &Provider,
        model: impl AsRef<str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let model = model.as_ref();
        if self.editable_setting().is_some() {
            self.persist(ModelChange::set_default(provider.clone(), model.to_owned()), window, cx);
        }
    }

    fn confirm_delete(
        &mut self,
        provider: &Provider,
        model: impl AsRef<str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let model = model.as_ref();
        let Some(setting) = self.editable_setting() else {
            return;
        };
        let Some(expected) = setting.model(provider, model).cloned() else {
            return;
        };
        let last = setting.models().len() == 1;
        let detail = if last {
            text::delete_last_warning()
        } else if setting.active_key() == Some(expected.key()) {
            text::delete_default_warning()
        } else {
            text::cannot_undo()
        };
        self.progress = Some(text::awaiting_deletion);
        cx.notify();
        let choice = window.prompt(
            PromptLevel::Warning,
            &text::delete_model_prompt(expected.unique_key()),
            Some(detail),
            &[PromptButton::cancel(text::cancel()), PromptButton::new(text::delete())],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            let confirmed = matches!(choice.await, Ok(1));
            let _ = view.update_in(cx, |this, window, cx| {
                this.progress = None;
                if confirmed {
                    this.persist(ModelChange::delete(expected, last), window, cx);
                } else {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn persist(&mut self, change: ModelChange, window: &Window, cx: &mut Context<Self>) {
        self.progress = Some(text::saving_models);
        self.feedback = None;
        cx.notify();
        let loader = self.loader.clone();
        let save = self.runtime.spawn(async move { persist_model_change(&loader, change).await });
        cx.spawn_in(window, async move |view, cx| {
            let result = save.await.unwrap_or(Err(text::save_interrupted));
            let _ = view.update_in(cx, |this, window, cx| {
                this.progress = None;
                this.feedback = Some(match result {
                    Ok((setting, feedback)) => {
                        this.setting = Some(setting);
                        if feedback.is_ok() {
                            if this
                                .focus
                                .as_ref()
                                .is_some_and(|focus| focus.page.contains_focused(window, cx))
                            {
                                this.focus_add(window, cx);
                            }
                            this.draft = None;
                        }
                        feedback
                    },
                    Err(message) => Err(message),
                });
                cx.notify();
            });
        })
        .detach();
    }
}
