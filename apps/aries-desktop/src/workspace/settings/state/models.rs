use std::sync::Arc;

use aries_settings::{ModelConfig, Setting, SettingError, SettingLoader};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tokio::runtime::Handle;
use tokio::sync::Mutex;

use crate::model_form::ModelForm;
use crate::workspace::settings::load_shared_setting;

pub struct ModelSettings {
    loader: Arc<Mutex<SettingLoader>>,
    runtime: Handle,
    setting: Option<Setting>,
    draft: Option<ModelDraft>,
    progress: Option<&'static str>,
    feedback: Option<Result<&'static str, SharedString>>,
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
    original: Option<(String, ModelConfig)>,
    form: ModelForm,
    _submit: Vec<Subscription>,
}

impl ModelDraft {
    fn new(
        existing: Option<(&str, &ModelConfig)>,
        window: &mut Window,
        cx: &mut Context<ModelSettings>,
    ) -> Self {
        let form = ModelForm::new(existing, window, cx);
        let submit = form
            .inputs()
            .into_iter()
            .map(|input| {
                cx.subscribe_in(input, window, |_, _, event, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        cx.defer_in(window, ModelSettings::save_draft);
                    }
                })
            })
            .collect();
        let original = existing.map(|(alias, config)| (alias.to_owned(), config.clone()));
        Self { original, form, _submit: submit }
    }
}

enum ModelChange {
    Save { original: Option<(String, ModelConfig)>, alias: String, config: ModelConfig },
    SetDefault(String),
    Delete { alias: String, expected: ModelConfig, warned_last: bool },
}

impl ModelChange {
    fn save(original: Option<(String, ModelConfig)>, alias: String, config: ModelConfig) -> Self {
        Self::Save { original, alias, config }
    }

    fn set_default(alias: &str) -> Self {
        Self::SetDefault(alias.to_owned())
    }

    fn delete(alias: String, expected: ModelConfig, warned_last: bool) -> Self {
        Self::Delete { alias, expected, warned_last }
    }

    fn apply(self, setting: &mut Setting) -> Result<&'static str, &'static str> {
        match self {
            Self::Save { original, alias, config } => {
                let original_alias = original.as_ref().map(|(alias, _)| alias.as_str());
                if original_alias != Some(alias.as_str()) && setting.model(&alias).is_some() {
                    return Err("此模型别名已存在，请换一个别名。");
                }
                if let Some((original_alias, expected)) = &original {
                    ensure_unchanged(setting, original_alias, expected)?;
                }
                let renamed = original_alias.filter(|name| *name != alias.as_str());
                let renamed_default = renamed.is_some() && setting.active_alias() == renamed;
                if let Some(original_alias) = renamed {
                    setting.remove_model(original_alias);
                }
                let default = renamed_default.then(|| alias.clone());
                setting.add_model(alias, config);
                if let Some(default) = default {
                    setting.activate(default).map_err(|_| "无法保留默认模型，未保存更改。")?;
                }
                Ok("模型已保存。")
            },
            Self::SetDefault(alias) => {
                setting.activate(alias).map_err(|_| "此模型已不存在，请重新选择。")?;
                Ok("已设为默认模型。")
            },
            Self::Delete { alias, expected, warned_last } => {
                ensure_unchanged(setting, &alias, &expected)?;
                if setting.models().len() == 1 && !warned_last {
                    return Err("此模型现在是最后一个模型，请重新确认删除。");
                }
                setting.remove_model(alias);
                Ok("模型已删除。")
            },
        }
    }
}

fn ensure_unchanged(
    setting: &Setting,
    alias: &str,
    expected: &ModelConfig,
) -> Result<(), &'static str> {
    let current = setting.model(alias).ok_or("此模型已不存在，请返回列表后重新选择。")?;
    let snapshot = |model: &ModelConfig| {
        serde_json::to_value(model).map_err(|_| "无法比较模型配置，未保存更改。")
    };
    if snapshot(current)? != snapshot(expected)? {
        return Err("此模型已在其他地方修改，请返回列表后重新操作。");
    }
    Ok(())
}

async fn load_setting(loader: &SettingLoader) -> Result<Setting, String> {
    load_shared_setting(loader).await.map_err(|error| {
        match error {
            SettingError::JsonParse { .. } => "模型配置文件格式无效。请修复文件后重试。",
            _ => "无法读取模型配置。请检查配置文件是否可读后重试。",
        }
        .to_owned()
    })
}

async fn persist_model_change(
    loader: &Mutex<SettingLoader>,
    change: ModelChange,
) -> Result<(Setting, Result<&'static str, &'static str>), String> {
    let loader = loader.lock().await;
    let mut setting = load_setting(&loader).await?;
    let feedback = change.apply(&mut setting);
    if feedback.is_ok() {
        loader
            .save(&setting)
            .await
            .map_err(|_| "无法保存模型配置。请检查配置文件是否可写后重试。".to_owned())?;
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
        self.progress = Some("正在读取模型配置…");
        self.feedback = None;
        cx.notify();
        let loader = self.loader.clone();
        let load = self.runtime.spawn(async move {
            let loader = loader.lock().await;
            load_setting(&loader).await
        });
        cx.spawn(async move |view, cx| {
            let result = load.await.unwrap_or_else(|_| Err("无法完成读取，请重试。".to_owned()));
            let _ = view.update(cx, |this, cx| {
                this.progress = None;
                match result {
                    Ok(setting) => this.setting = Some(setting),
                    Err(message) => {
                        this.setting = None;
                        this.feedback = Some(Err(SharedString::from(message)));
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

    fn open_draft(&mut self, alias: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.list_enabled() {
            return;
        }
        let existing = alias
            .and_then(|alias| self.setting.as_ref()?.model(alias).map(|config| (alias, config)));
        if alias.is_some() && existing.is_none() {
            return;
        }
        let draft = ModelDraft::new(existing, window, cx);
        let first = draft.form.inputs()[0].clone();
        let first_id = first.entity_id();
        self.draft = Some(draft);
        self.feedback = None;
        cx.on_next_frame(window, move |this, window, cx| {
            if this
                .draft
                .as_ref()
                .is_some_and(|draft| draft.form.inputs()[0].entity_id() == first_id)
            {
                first.update(cx, |input, cx| input.focus(window, cx));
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
        match draft.form.draft(cx) {
            Ok((alias, config)) => {
                self.persist(ModelChange::save(draft.original.clone(), alias, config), window, cx);
            },
            Err(message) => {
                self.feedback = Some(Err(message.into()));
                cx.notify();
            },
        }
    }

    fn set_default(&mut self, alias: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.list_enabled() {
            self.persist(ModelChange::set_default(alias), window, cx);
        }
    }

    fn confirm_delete(&mut self, alias: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.list_enabled() {
            return;
        }
        let Some(setting) = &self.setting else {
            return;
        };
        let Some(expected) = setting.model(alias).cloned() else {
            return;
        };
        let last = setting.models().len() == 1;
        let detail = if last {
            "这是最后一个模型。删除后，需要添加新模型才能开始对话。"
        } else if setting.active_alias() == Some(alias) {
            "删除后，其余模型中按别名排序的第一项将成为默认模型。"
        } else {
            "此操作无法撤销。"
        };
        self.progress = Some("等待确认删除…");
        cx.notify();
        let choice = window.prompt(
            PromptLevel::Warning,
            &format!("删除模型「{alias}」？"),
            Some(detail),
            &[PromptButton::cancel("取消"), PromptButton::new("删除")],
            cx,
        );
        let alias = alias.to_owned();
        cx.spawn_in(window, async move |view, cx| {
            let confirmed = matches!(choice.await, Ok(1));
            let _ = view.update_in(cx, |this, window, cx| {
                this.progress = None;
                if confirmed {
                    this.persist(ModelChange::delete(alias, expected, last), window, cx);
                } else {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn persist(&mut self, change: ModelChange, window: &Window, cx: &mut Context<Self>) {
        self.progress = Some("正在保存模型配置…");
        self.feedback = None;
        cx.notify();
        let loader = self.loader.clone();
        let save = self.runtime.spawn(async move { persist_model_change(&loader, change).await });
        cx.spawn_in(window, async move |view, cx| {
            let result = save.await.unwrap_or_else(|_| Err("无法完成保存，请重试。".to_owned()));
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
                        feedback.map_err(SharedString::from)
                    },
                    Err(message) => Err(SharedString::from(message)),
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
            .label("添加模型…")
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
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("模型"))
                    .child(add),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("与 CLI 共用配置。修改对之后打开的会话生效。"),
            )
            .children(self.render_feedback(cx))
            .when(matches!(self.feedback, Some(Err(_))), |list| {
                list.child(
                    div().child(
                        Button::new("reload-models")
                            .label("重新读取")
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
                                    .child("还没有配置模型。添加模型后即可开始对话。"),
                            )
                        })
                        .children(setting.models().enumerate().map(|(ix, (alias, config))| {
                            self.render_row(
                                alias,
                                config,
                                setting.active_alias() == Some(alias),
                                ix != 0,
                                cx,
                            )
                        })),
                )
            })
    }

    fn render_row(
        &self,
        alias: &str,
        config: &ModelConfig,
        is_default: bool,
        separated: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let disabled = !self.list_enabled();
        let alias = SharedString::from(alias.to_owned());
        let edit = alias.clone();
        let default = alias.clone();
        let delete = alias.clone();
        div()
            .id(SharedString::from(format!("settings-model:{alias}")))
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
                                    .child(alias.clone()),
                            )
                            .when(is_default, |row| {
                                row.child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("默认"),
                                )
                            }),
                    )
                    .child(div().truncate().text_xs().text_color(theme.muted_foreground).child(
                        format!(
                            "{} / {}",
                            ModelForm::provider_label(config.provider()),
                            config.model()
                        ),
                    )),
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
                            .label("设为默认")
                            .accessibility_label(format!("将 {alias} 设为默认模型"))
                            .disabled(disabled || is_default)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_default(default.as_ref(), window, cx);
                            })),
                    )
                    .child(
                        Button::new("edit")
                            .ghost()
                            .small()
                            .label("编辑…")
                            .accessibility_label(format!("编辑模型 {alias}"))
                            .disabled(disabled)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_draft(Some(edit.as_ref()), window, cx);
                            })),
                    )
                    .child(
                        Button::new("delete")
                            .ghost()
                            .small()
                            .label("删除…")
                            .accessibility_label(format!("删除模型 {alias}"))
                            .disabled(disabled)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.confirm_delete(delete.as_ref(), window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_editor(&self, draft: &ModelDraft, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let disabled = self.progress.is_some();
        let heading = match &draft.original {
            Some((alias, _)) => format!("编辑模型「{alias}」"),
            None => "添加模型".to_owned(),
        };
        let form = draft.form.render(
            disabled,
            cx,
            cx.listener(|this, ix, _, cx| {
                if this.progress.is_none()
                    && let Some(draft) = &mut this.draft
                {
                    draft.form.set_provider(*ix);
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
                                    .label("取消")
                                    .disabled(disabled)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.cancel_draft(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("save-model-draft")
                                    .primary()
                                    .label("保存")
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
                    .child(progress),
            );
        }
        Some(match self.feedback.as_ref()? {
            Ok(message) => div().text_color(theme.muted_foreground).child(*message),
            Err(message) => div().text_color(theme.danger).child(message.clone()),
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
