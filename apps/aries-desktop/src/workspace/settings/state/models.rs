use std::sync::Arc;

use aries_settings::{ModelConfig, Provider, Setting, SettingError, SettingLoader};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tokio::runtime::Handle;
use tokio::sync::Mutex;

use crate::i18n::settings as text;
use crate::model_form::ModelForm;
use crate::workspace::settings::load_shared_setting;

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

enum ModelChange {
    Save { original: Option<Arc<ModelConfig>>, config: ModelConfig },
    SetDefault(Provider, String),
    Delete { expected: ModelConfig, warned_last: bool },
}

impl ModelChange {
    fn save(original: Option<Arc<ModelConfig>>, config: ModelConfig) -> Self {
        Self::Save { original, config }
    }

    fn set_default(provider: Provider, model: String) -> Self {
        Self::SetDefault(provider, model)
    }

    fn delete(expected: ModelConfig, warned_last: bool) -> Self {
        Self::Delete { expected, warned_last }
    }

    fn apply(self, setting: &mut Setting) -> ModelFeedback {
        match self {
            Self::Save { original, config } => {
                let original_key = original.as_deref().map(ModelConfig::key);
                let (provider, model) = config.key();
                if original_key != Some((provider, model))
                    && setting.model(provider, model).is_some()
                {
                    return Err(text::duplicate_model);
                }
                if let Some(expected) = original.as_deref() {
                    ensure_unchanged(setting, expected)?;
                }
                let renamed = original_key.filter(|key| *key != config.key());
                let default = (renamed.is_some() && setting.active_key() == renamed)
                    .then(|| (provider.clone(), model.to_owned()));
                if let Some((provider, model)) = renamed {
                    setting.remove_model(provider, model);
                }
                setting.add_model(config);
                if let Some((provider, model)) = default {
                    setting
                        .activate(&provider, &model)
                        .map_err(|_| text::default_not_preserved as text::Message)?;
                }
                Ok(text::model_saved)
            },
            Self::SetDefault(provider, model) => {
                setting
                    .activate(&provider, &model)
                    .map_err(|_| text::model_gone as text::Message)?;
                Ok(text::default_changed)
            },
            Self::Delete { expected, warned_last } => {
                ensure_unchanged(setting, &expected)?;
                if setting.models().len() == 1 && !warned_last {
                    return Err(text::confirm_last_again);
                }
                setting.remove_model(&expected.provider, &expected.model);
                Ok(text::model_deleted)
            },
        }
    }
}

fn ensure_unchanged(setting: &Setting, expected: &ModelConfig) -> Result<(), text::Message> {
    let current = setting
        .model(&expected.provider, &expected.model)
        .ok_or(text::model_removed as text::Message)?;
    if current.api_key != expected.api_key || current.base_url != expected.base_url {
        return Err(text::model_modified);
    }
    Ok(())
}

async fn load_setting(loader: &SettingLoader) -> Result<Setting, text::Message> {
    load_shared_setting(loader).await.map_err(|error| match error {
        SettingError::JsonParse { .. } => text::invalid_model_file as text::Message,
        _ => text::model_read_failed as text::Message,
    })
}

async fn persist_model_change(
    loader: &Mutex<SettingLoader>,
    change: ModelChange,
) -> Result<(Setting, ModelFeedback), text::Message> {
    let loader = loader.lock().await;
    let mut setting = load_setting(&loader).await?;
    let feedback = change.apply(&mut setting);
    if feedback.is_ok() {
        loader.save(&setting).await.map_err(|_| text::model_write_failed as text::Message)?;
    }
    Ok((setting, feedback))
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

    fn list_enabled(&self) -> bool {
        self.setting.is_some() && self.progress.is_none() && self.draft.is_none()
    }

    fn open_draft(
        &mut self,
        key: Option<(&Provider, &str)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.list_enabled() {
            return;
        }
        let existing =
            key.and_then(|(provider, model)| self.setting.as_ref()?.model(provider, model));
        if key.is_some() && existing.is_none() {
            return;
        }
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
        if self.list_enabled() {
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
        if !self.list_enabled() {
            return;
        }
        let Some(setting) = &self.setting else {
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

    fn render_list(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let disabled = !self.list_enabled();
        let add = Button::new("add-model")
            .label(text::add_model_action())
            .small()
            .disabled(disabled)
            .when_some(self.focus.as_ref(), |button, focus| button.track_focus(&focus.add))
            .on_click(cx.listener(|this, _, window, cx| this.open_draft(None, window, cx)));
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(text::models()))
                    .child(add),
            )
            .child(div().text_xs().text_color(theme.muted_foreground).child(text::models_hint()))
            .children(self.render_feedback(cx))
            .when(matches!(self.feedback, Some(Err(_))), |list| {
                list.child(
                    div().child(
                        Button::new("reload-models")
                            .label(text::reload())
                            .small()
                            .disabled(self.progress.is_some())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.focus_add(window, cx);
                                this.open(cx);
                            })),
                    ),
                )
            })
            .when_some(self.setting.as_ref(), |list, setting| {
                list.child(
                    div()
                        .rounded(theme.radius_tokens().lg)
                        .bg(theme.group_box)
                        .when(!setting.has_models(), |group| {
                            group.child(
                                div()
                                    .p_3()
                                    .text_color(theme.muted_foreground)
                                    .child(text::no_models()),
                            )
                        })
                        .children(setting.models().enumerate().map(|(ix, config)| {
                            self.render_row(
                                config,
                                setting.active_key() == Some(config.key()),
                                ix != 0,
                                cx,
                            )
                        })),
                )
            })
    }

    fn render_row(
        &self,
        config: &ModelConfig,
        is_default: bool,
        separated: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let disabled = !self.list_enabled();
        let label = config.unique_key();
        let edit = (config.provider.clone(), config.model.clone());
        let (default_provider, default_model) = edit.clone();
        let (delete_provider, delete_model) = edit.clone();
        let (edit_provider, edit_model) = edit;
        div()
            .id(SharedString::from(format!(
                "settings-model:{}:{label}",
                config.provider.as_str().len()
            )))
            .flex()
            .items_center()
            .gap_3()
            .mx_3()
            .py_2()
            .when(separated, |row| row.border_t_1().border_color(theme.border))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(config.model.clone()),
                            )
                            .when(is_default, |row| {
                                row.child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(text::default_model_badge()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(config.provider.to_string()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        Button::new("set-default")
                            .ghost()
                            .small()
                            .label(text::set_default())
                            .accessibility_label(text::set_default_model(&label))
                            .disabled(disabled || is_default)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_default(&default_provider, &default_model, window, cx);
                            })),
                    )
                    .child(
                        Button::new("edit")
                            .ghost()
                            .small()
                            .label(text::edit_action())
                            .accessibility_label(text::edit_model(&label))
                            .disabled(disabled)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_draft(Some((&edit_provider, &edit_model)), window, cx);
                            })),
                    )
                    .child(
                        Button::new("delete")
                            .ghost()
                            .small()
                            .label(text::delete_action())
                            .accessibility_label(text::delete_model(label))
                            .disabled(disabled)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.confirm_delete(&delete_provider, &delete_model, window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_editor(&self, draft: &ModelDraft, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let disabled = self.progress.is_some();
        let heading = match &draft.original {
            Some(original) => text::edit_model_title(original.unique_key()),
            None => text::add_model().to_owned(),
        };
        let form = draft.form.read(cx).render(
            disabled,
            cx,
            cx.listener(|this, ix, window, cx| {
                if this.progress.is_none()
                    && let Some(draft) = &this.draft
                {
                    draft.form.update(cx, |form, cx| form.set_provider(*ix, window, cx));
                    this.feedback = None;
                    cx.notify();
                }
            }),
        );
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(heading))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_3()
                    .rounded(theme.radius_tokens().lg)
                    .bg(theme.group_box)
                    .child(form)
                    .children(self.render_feedback(cx))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("cancel-model-draft")
                                    .label(text::cancel())
                                    .disabled(disabled)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.cancel_draft(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("save-model-draft")
                                    .primary()
                                    .label(text::save())
                                    .disabled(disabled)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.save_draft(window, cx);
                                    })),
                            ),
                    ),
            )
    }

    fn render_feedback(&self, cx: &App) -> Option<Div> {
        let theme = cx.theme();
        if let Some(progress) = self.progress {
            return Some(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_color(theme.muted_foreground)
                    .child(Spinner::new().small())
                    .child(progress()),
            );
        }
        Some(match self.feedback.as_ref()? {
            Ok(message) => div().text_color(theme.muted_foreground).child(message()),
            Err(message) => div().text_color(theme.danger).child(message()),
        })
    }
}

impl Render for ModelSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .min_w_0()
            .text_sm()
            .text_color(cx.theme().foreground)
            .when_some(self.focus.as_ref(), |page, focus| page.track_focus(&focus.page))
            .child(match &self.draft {
                Some(draft) => self.render_editor(draft, cx),
                None => self.render_list(cx),
            })
    }
}
