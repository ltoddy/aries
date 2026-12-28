use agent_client_protocol::v1::schema::{
    SessionConfigKind, SessionConfigOption, SessionConfigOptionCategory, SessionConfigSelectOption,
    SessionConfigSelectOptions, SessionConfigValueId, SessionId, SetSessionConfigOptionRequest,
};
use gpui_kit::assets::IconName;
use gpui_kit::base::SelectableText;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme, Disableable, Side, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::session as text;
use crate::workspace::SessionView;
use crate::workspace::session::model::config;
use crate::workspace::settings::palette::Palette;

pub fn render_session_config(
    owner: &SessionView,
    p: Palette,
    cx: &mut Context<SessionView>,
) -> impl IntoElement {
    div()
        .id("session-config")
        .flex()
        .flex_col()
        .gap_1()
        .child(div().flex().min_w_0().children(render_options(owner, p, cx)))
        .when_some(owner.configuration().error().map(str::to_owned), |view, error| {
            view.child(
                div()
                    .px_2()
                    .text_xs()
                    .text_color(p.danger())
                    .child(SelectableText::new("session-config-error-text", error)),
            )
        })
}

fn render_options(
    owner: &SessionView,
    p: Palette,
    cx: &Context<SessionView>,
) -> Option<AnyElement> {
    let session_id = owner.execution().session_id()?.clone();
    let options = owner.execution().conversation().config_options();
    if options.is_empty() {
        return None;
    }
    let enabled = owner.is_session_idle()
        && !owner.execution().is_disconnected()
        && options.iter().any(has_choices);
    let view = cx.weak_entity();
    Some(
        Button::new(SharedString::from(format!("session-options:{session_id}")))
            .ghost()
            .small()
            .rounded(cx.theme().radius_full())
            .bg(p.bubble())
            .text_color(p.muted())
            .icon(IconName::Settings2)
            .label(text::options())
            .dropdown_caret(true)
            .disabled(!enabled)
            .dropdown_menu_with_anchor(Anchor::BottomLeft, move |mut menu, window, cx| {
                let Some(owner) = view.upgrade() else { return menu };
                let owner = owner.read(cx);
                if owner.execution().session_id() != Some(&session_id)
                    || !owner.is_session_idle()
                    || owner.execution().is_disconnected()
                {
                    return menu;
                }
                let options = owner.execution().conversation().config_options().to_vec();
                menu = menu.accessibility_label(text::options()).scrollable(true);
                for option in options {
                    let label = config::value_name(&option).map_or_else(
                        || option.name.clone(),
                        |value| text::config_value(&option.name, value),
                    );
                    let icon = option_icon(&option);
                    if has_choices(&option) {
                        let submenu = PopupMenu::build(window, cx, |menu, window, cx| {
                            option_menu(menu, &view, &session_id, &option, window, cx)
                        });
                        menu = menu.item(PopupMenuItem::submenu(label, submenu).icon(icon));
                    } else {
                        menu = menu.item(PopupMenuItem::new(label).icon(icon).disabled(true));
                    }
                }
                menu
            })
            .into_any_element(),
    )
}

fn option_icon(option: &SessionConfigOption) -> IconName {
    match &option.category {
        Some(SessionConfigOptionCategory::Mode) => IconName::Bot,
        Some(SessionConfigOptionCategory::Model) => IconName::Cpu,
        Some(SessionConfigOptionCategory::ThoughtLevel) => IconName::Brain,
        Some(SessionConfigOptionCategory::Other(_)) => IconName::Shield,
        _ => IconName::Settings2,
    }
}

fn has_choices(option: &SessionConfigOption) -> bool {
    match &option.kind {
        SessionConfigKind::Select(select) => {
            config::select_options(&select.options).next().is_some()
        },
        SessionConfigKind::Boolean(_) => true,
        _ => false,
    }
}

fn option_menu(
    mut menu: PopupMenu,
    view: &WeakEntity<SessionView>,
    session_id: &SessionId,
    option: &SessionConfigOption,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    menu = menu.check_side(Side::Right).scrollable(true);
    match &option.kind {
        SessionConfigKind::Select(select) => match &select.options {
            SessionConfigSelectOptions::Ungrouped(choices) => {
                menu = select_items(menu, view, session_id, option, choices, &select.current_value);
            },
            SessionConfigSelectOptions::Grouped(groups) => {
                for group in groups.iter().filter(|group| !group.options.is_empty()) {
                    let current =
                        group.options.iter().find(|choice| choice.value == select.current_value);
                    let label = current.map_or_else(
                        || group.name.clone(),
                        |choice| format!("{} · {}", group.name, choice.name),
                    );
                    let submenu = PopupMenu::build(window, cx, |menu, _, _| {
                        select_items(
                            menu.check_side(Side::Right).scrollable(true),
                            view,
                            session_id,
                            option,
                            &group.options,
                            &select.current_value,
                        )
                    });
                    let item = PopupMenuItem::submenu(label, submenu);
                    menu = menu.item(if current.is_some() {
                        item.icon(IconName::Check)
                    } else {
                        item
                    });
                }
            },
            _ => {},
        },
        SessionConfigKind::Boolean(current) => {
            for (value, name) in [(true, text::on()), (false, text::off())] {
                menu = menu.item(config_item(
                    view.clone(),
                    SetSessionConfigOptionRequest::new(
                        session_id.clone(),
                        option.id.clone(),
                        value,
                    ),
                    name,
                    value == current.current_value,
                ));
            }
        },
        _ => {},
    }
    menu
}

fn select_items(
    mut menu: PopupMenu,
    view: &WeakEntity<SessionView>,
    session_id: &SessionId,
    option: &SessionConfigOption,
    choices: &[SessionConfigSelectOption],
    current: &SessionConfigValueId,
) -> PopupMenu {
    for choice in choices {
        menu = menu.item(config_item(
            view.clone(),
            SetSessionConfigOptionRequest::new(
                session_id.clone(),
                option.id.clone(),
                choice.value.clone(),
            ),
            choice.name.clone(),
            &choice.value == current,
        ));
    }
    menu
}

fn config_item(
    view: WeakEntity<SessionView>,
    request: SetSessionConfigOptionRequest,
    name: impl Into<SharedString>,
    selected: bool,
) -> PopupMenuItem {
    PopupMenuItem::new(name).checked(selected).on_click(move |_, _, cx| {
        let _ = view.update(cx, |this, cx| this.set_session_config(request.clone(), cx));
    })
}
