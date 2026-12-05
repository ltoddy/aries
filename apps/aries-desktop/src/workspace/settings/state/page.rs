use crate::workspace::settings::preferences::{PET_SIZE_MAX, PET_SIZE_MIN};
use crate::workspace::settings::state::*;
use crate::workspace::settings::ui::settings_row_chrome;

impl Render for SettingsState {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.weak_entity();
        let page = self.page;
        let appearance = self.settings.appearance();
        let send_key = self.settings.send_key();
        let send_keys = [SendKey::Enter, SendKey::CommandEnter];
        let send_key_view = view.clone();
        let font_size = self.settings.font_size();
        let pet_size = self.settings.pet_size();
        let pet_visible = self.settings.pet_visible();
        let font_select = self.font_select.clone();
        let error = self.settings_error.clone();
        let saving = self.settings_saving;
        let path = self.preferences_path.display();
        let appearances = [Appearance::System, Appearance::Light, Appearance::Dark];
        let theme_view = view.clone();
        let retry = view.clone();
        let pet_switch = view.clone();
        let navigation = div().flex().flex_col().gap_1().children(
            [
                SettingsPage::Appearance,
                SettingsPage::Profile,
                SettingsPage::Models,
                SettingsPage::MessageInput,
                SettingsPage::Shortcuts,
            ]
            .into_iter()
            .map(|target| {
                let view = view.clone();
                Button::new(target.id())
                    .ghost()
                    .small()
                    .label(target.label())
                    .when(page == target, |button| button.font_weight(FontWeight::SEMIBOLD))
                    .w_full()
                    .justify_start()
                    .selected(page == target)
                    .on_click(move |_, _, cx| {
                        let _ = view.update(cx, |this, cx| {
                            this.page = target;
                            if target == SettingsPage::Models {
                                this.models.update(cx, |models, cx| models.open(cx));
                            }
                            cx.notify();
                        });
                    })
            }),
        );
        let page_content = div()
            .flex()
            .flex_col()
            .gap_6()
            .p_5()
            .text_sm()
            .text_color(cx.theme().foreground)
            .when(page == SettingsPage::Models, |content| content.child(self.models.clone()))
            .when(page == SettingsPage::Profile, |content| content.child(self.profile.clone()))
            .when(page == SettingsPage::Appearance, |content| {
                let languages = [Language::Chinese, Language::English];
                let language_group = RadioGroup::new("settings-language")
                    .selected_index(
                        languages.iter().position(|value| *value == self.settings.language()),
                    )
                    .children([
                        Radio::new("language-zh").small().label("简体中文"),
                        Radio::new("language-en").small().label("English"),
                    ])
                    .on_change(cx.listener(move |this, index, _, cx| {
                        if let Some(&language) = languages.get(*index) {
                            this.set_language(language, cx);
                        }
                    }));
                let font_size_view = view.clone();
                let font_size_stepper = settings_value_stepper(
                    Button::new("settings-font-smaller")
                        .disabled(font_size <= 12.0)
                        .accessibility_label(text::smaller_font()),
                    Button::new("settings-font-reset")
                        .label(format!("{font_size} px"))
                        .tooltip(text::reset_font_hint())
                        .accessibility_label(text::reset_font()),
                    Button::new("settings-font-larger")
                        .disabled(font_size >= 24.0)
                        .accessibility_label(text::larger_font()),
                    move |action, cx| {
                        let _ = font_size_view
                            .update(cx, |this, cx| this.change_font_size(action.step(), cx));
                    },
                );
                let pet_size_view = view.clone();
                let pet_size_stepper = settings_value_stepper(
                    Button::new("settings-pet-smaller")
                        .disabled(pet_size <= PET_SIZE_MIN)
                        .accessibility_label(text::smaller_pet()),
                    Button::new("settings-pet-reset")
                        .label(format!("{pet_size}%"))
                        .tooltip(text::reset_pet_hint())
                        .accessibility_label(text::reset_pet()),
                    Button::new("settings-pet-larger")
                        .disabled(pet_size >= PET_SIZE_MAX)
                        .accessibility_label(text::larger_pet()),
                    move |action, cx| {
                        let _ = pet_size_view
                            .update(cx, |this, cx| this.change_pet_size(action.step(), cx));
                    },
                );
                content
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(text::language()))
                            .child(
                                div()
                                    .p_3()
                                    .rounded(cx.theme().radius_tokens().lg)
                                    .bg(cx.theme().group_box)
                                    .child(language_group),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(text::theme()))
                            .child(
                                div()
                                    .p_3()
                                    .rounded(cx.theme().radius_tokens().lg)
                                    .bg(cx.theme().group_box)
                                    .child(
                                        RadioGroup::new("settings-theme")
                                            .selected_index(
                                                appearances
                                                    .iter()
                                                    .position(|value| *value == appearance),
                                            )
                                            .children([
                                                Radio::new("theme-system")
                                                    .small()
                                                    .label(text::system_theme()),
                                                Radio::new("theme-light")
                                                    .small()
                                                    .label(text::light_theme()),
                                                Radio::new("theme-dark")
                                                    .small()
                                                    .label(text::dark_theme()),
                                            ])
                                            .on_change(move |index, _, cx| {
                                                if let Some(appearance) = appearances.get(*index) {
                                                    let _ = theme_view.update(cx, |this, cx| {
                                                        this.set_appearance(*appearance, cx)
                                                    });
                                                }
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div().font_weight(FontWeight::SEMIBOLD).child(text::typography()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .rounded(cx.theme().radius_tokens().lg)
                                    .bg(cx.theme().group_box)
                                    .child(
                                        appearance_row(text::font_family(), false, cx).child(
                                            div().flex_1().min_w_0().child(
                                                Select::new(&font_select)
                                                    .small()
                                                    .id("settings-font-family")
                                                    .accessibility_label(text::font_family())
                                                    .search_placeholder(text::search_fonts())
                                                    .menu_max_h(rems(16.))
                                                    .w_full(),
                                            ),
                                        ),
                                    )
                                    .child(
                                        appearance_row(text::font_size(), true, cx)
                                            .child(font_size_stepper),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(text::font_range()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(text::pet()))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .rounded(cx.theme().radius_tokens().lg)
                                    .bg(cx.theme().group_box)
                                    .child(
                                        appearance_row(text::visible(), false, cx).child(
                                            div()
                                                .flex()
                                                .flex_1()
                                                .min_w_0()
                                                .items_center()
                                                .justify_end()
                                                .child(
                                                    Switch::new("settings-pet-visible")
                                                        .small()
                                                        .checked(pet_visible)
                                                        .accessibility_label(text::show_pet())
                                                        .on_change(move |checked, _, cx| {
                                                            let _ = pet_switch.update(
                                                                cx,
                                                                |this, cx| {
                                                                    this.set_pet_visible(
                                                                        *checked, cx,
                                                                    )
                                                                },
                                                            );
                                                        }),
                                                ),
                                        ),
                                    )
                                    .child(
                                        appearance_row(text::size(), true, cx)
                                            .child(pet_size_stepper),
                                    )
                                    .child(
                                        div()
                                            .mx_2p5()
                                            .pb_2()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(text::pet_range(PET_SIZE_MIN, PET_SIZE_MAX)),
                                    ),
                            ),
                    )
            })
            .when(page == SettingsPage::MessageInput, |content| {
                content.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(text::send_key()))
                        .child(
                            div()
                                .p_3()
                                .rounded(cx.theme().radius_tokens().lg)
                                .bg(cx.theme().group_box)
                                .child(
                                    RadioGroup::new("settings-send-key")
                                        .selected_index(
                                            send_keys.iter().position(|key| *key == send_key),
                                        )
                                        .children([
                                            Radio::new("send-key-enter").small().label(
                                                text::send_key_choice(
                                                    SendKey::Enter.send_label(),
                                                    SendKey::Enter.newline_label(),
                                                ),
                                            ),
                                            Radio::new("send-key-command-enter").small().label(
                                                text::send_key_choice(
                                                    SendKey::CommandEnter.send_label(),
                                                    SendKey::CommandEnter.newline_label(),
                                                ),
                                            ),
                                        ])
                                        .on_change(move |index, _, cx| {
                                            if let Some(send_key) = send_keys.get(*index) {
                                                let _ = send_key_view.update(cx, |this, cx| {
                                                    this.set_send_key(*send_key, cx);
                                                });
                                            }
                                        }),
                                ),
                        ),
                )
            })
            .when(page == SettingsPage::Shortcuts, |content| {
                content.child(render_shortcuts(send_key, cx))
            });
        div().id("settings-page").size_full().min_h_0().flex().flex_col().child(
            div()
                .w_full()
                .max_w(rems(72.))
                .mx_auto()
                .min_w_0()
                .min_h_0()
                .flex_1()
                .p_6()
                .flex()
                .flex_col()
                .gap_3()
                .text_sm()
                .text_color(cx.theme().foreground)
                .child(
                    div()
                        .flex()
                        .items_stretch()
                        .flex_1()
                        .min_h_0()
                        .rounded(cx.theme().radius_tokens().lg)
                        .bg(cx.theme().background)
                        .child(
                            div()
                                .w(rems(9.))
                                .min_h_0()
                                .flex_shrink_0()
                                .bg(cx.theme().sidebar)
                                .rounded_l(cx.theme().radius_tokens().lg)
                                .child(div().p_2().child(navigation))
                                .overflow_y_scrollbar()
                                .id("settings-navigation"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .bg(cx.theme().background)
                                .rounded_r(cx.theme().radius_tokens().lg)
                                .child(page_content)
                                .overflow_y_scrollbar()
                                .id(page.id()),
                        ),
                )
                .children(
                    (!matches!(page, SettingsPage::Models | SettingsPage::Profile)).then_some(
                        div()
                            .id("settings-save-status")
                            .h_auto()
                            .max_h(rems(8.))
                            .flex_shrink_0()
                            .overflow_y_scrollbar()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(text::autosave_hint()),
                                    )
                                    .when(saving, |content| {
                                        content.child(
                                            div()
                                                .text_sm()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(text::saving()),
                                        )
                                    })
                                    .when_some(error, |content, error| {
                                        content.child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .text_color(cx.theme().danger)
                                                        .child(error),
                                                )
                                                .child(
                                                    Button::new("settings-retry")
                                                        .label(text::retry_save())
                                                        .small()
                                                        .disabled(saving)
                                                        .on_click(move |_, _, cx| {
                                                            let _ = retry.update(cx, |this, cx| {
                                                                this.save_settings(cx)
                                                            });
                                                        }),
                                                ),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_xs()
                                            .whitespace_normal()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(text::settings_path(path)),
                                    ),
                            ),
                    ),
                ),
        )
    }
}

fn appearance_row(label: &'static str, separated: bool, cx: &App) -> Div {
    settings_row_chrome(separated, cx).child(div().min_w(rems(3.)).flex_shrink_0().child(label))
}

enum ValueStepperAction {
    Decrease,
    Reset,
    Increase,
}

impl ValueStepperAction {
    fn decrease() -> Self {
        Self::Decrease
    }

    fn reset() -> Self {
        Self::Reset
    }

    fn increase() -> Self {
        Self::Increase
    }

    fn step(self) -> i32 {
        match self {
            Self::Decrease => -1,
            Self::Reset => 0,
            Self::Increase => 1,
        }
    }
}

fn settings_value_stepper(
    decrease: Button,
    reset: Button,
    increase: Button,
    on_action: impl Fn(ValueStepperAction, &mut App) + Clone + 'static,
) -> Div {
    let on_decrease = on_action.clone();
    let on_reset = on_action.clone();
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .justify_end()
        .gap_1()
        .child(
            decrease
                .icon(IconName::Minus)
                .small()
                .on_click(move |_, _, cx| on_decrease(ValueStepperAction::decrease(), cx)),
        )
        .child(
            reset
                .small()
                .w(rems(4.5))
                .on_click(move |_, _, cx| on_reset(ValueStepperAction::reset(), cx)),
        )
        .child(
            increase
                .icon(IconName::Plus)
                .small()
                .on_click(move |_, _, cx| on_action(ValueStepperAction::increase(), cx)),
        )
}
