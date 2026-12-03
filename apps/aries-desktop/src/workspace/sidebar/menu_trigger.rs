use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{DropdownMenu, PopupMenu};
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::*;

pub fn sidebar_menu_trigger(
    id: impl Into<ElementId>,
    tooltip: &'static str,
    label: String,
    configure: impl FnOnce(Button) -> Button,
    menu: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
) -> impl IntoElement {
    configure(
        Button::new(id)
            .icon(Icon::new(IconName::Ellipsis).size(rems(0.8125)))
            .ghost()
            .small()
            .tooltip(tooltip)
            .accessibility_label(label),
    )
    .dropdown_menu_with_anchor(Anchor::TopRight, menu)
}
