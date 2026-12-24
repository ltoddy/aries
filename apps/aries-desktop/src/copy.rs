use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::{ElementId, SharedString};

pub fn copy_button(
    id: impl Into<ElementId>,
    value: impl Into<SharedString>,
    label: impl Into<SharedString>,
) -> Clipboard {
    let label = label.into();
    Clipboard::new(id).value(value).accessibility_label(label.clone()).tooltip(label)
}

pub fn copy_id(namespace: impl std::fmt::Display, value: impl AsRef<str>) -> SharedString {
    let value = value.as_ref();
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    SharedString::from(format!("{namespace}:copy:{}", hasher.finish()))
}
