use std::borrow::Cow;

use agent_client_protocol::v1::schema::{
    SessionConfigKind, SessionConfigOption, SessionConfigOptionValue, SessionConfigSelectOption,
    SessionConfigSelectOptions,
};

use crate::i18n::session as text;

pub fn select_options(
    options: &SessionConfigSelectOptions,
) -> impl Iterator<Item = &SessionConfigSelectOption> {
    let (options, groups) = match options {
        SessionConfigSelectOptions::Ungrouped(options) => (options.as_slice(), [].as_slice()),
        SessionConfigSelectOptions::Grouped(groups) => ([].as_slice(), groups.as_slice()),
        _ => ([].as_slice(), [].as_slice()),
    };
    options.iter().chain(groups.iter().flat_map(|group| &group.options))
}

pub fn value_name(option: &SessionConfigOption) -> Option<Cow<'_, str>> {
    match &option.kind {
        SessionConfigKind::Select(select) => match &select.options {
            SessionConfigSelectOptions::Ungrouped(choices) => choices
                .iter()
                .find(|choice| choice.value == select.current_value)
                .map(|choice| Cow::Borrowed(choice.name.as_str())),
            SessionConfigSelectOptions::Grouped(groups) => groups.iter().find_map(|group| {
                let choice =
                    group.options.iter().find(|choice| choice.value == select.current_value)?;
                Some(Cow::Owned(format!("{} · {}", group.name, choice.name)))
            }),
            _ => None,
        },
        SessionConfigKind::Boolean(value) => {
            Some(Cow::Borrowed(if value.current_value { text::on() } else { text::off() }))
        },
        _ => None,
    }
}

pub fn can_select(option: &SessionConfigOption, value: &SessionConfigOptionValue) -> bool {
    match (&option.kind, value) {
        (SessionConfigKind::Select(select), SessionConfigOptionValue::ValueId { value }) => {
            value != &select.current_value
                && select_options(&select.options).any(|choice| &choice.value == value)
        },
        (SessionConfigKind::Boolean(current), SessionConfigOptionValue::Boolean { value }) => {
            *value != current.current_value
        },
        _ => false,
    }
}
