use std::sync::Arc;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, Pixels, WindowAppearance, px, rgba};

use crate::workspace::settings::Appearance;

const COMPONENT_ARC: f32 = 8.;
const SURFACE_ARC: f32 = 20.;
const CONTROL_RADIUS: Pixels = px(COMPONENT_ARC / 2.);
const SURFACE_RADIUS: Pixels = px(SURFACE_ARC / 2.);

#[derive(Debug, PartialEq)]
struct ThemeColors {
    main_window_bg: u32,
    main_window_border: u32,
    surface_border: u32,
    main_window_tab_selected_bg: u32,
    editor_bg: u32,
    editor_bg_inline: u32,
    editor_border: u32,
    editor_text: u32,
    tool_window_bg: u32,
    tool_window_border: u32,
    popup_bg: u32,
    popup_border: u32,
    popup_completion_match_text: u32,
    dialog_bg_inline: u32,
    dialog_border: u32,
    table_stripe: u32,
    user_message_bg: u32,
    text_default: u32,
    text_muted: u32,
    text_disabled: u32,
    text_over_accent: u32,
    text_error: u32,
    text_success: u32,
    text_warning: u32,
    text_link: u32,
    control_error_bg: u32,
    control_success_bg: u32,
    control_warning_bg: u32,
    transparent: u32,
    control_border: u32,
    control_bg_raised: u32,
    control_bg_small: u32,
    control_brand_bg: u32,
    control_brand_border: u32,
    button_bg: u32,
    filled_hover_overlay: u32,
    filled_pressed_overlay: u32,
    toolbar_hover: u32,
    toolbar_pressed: u32,
    selection_active: u32,
    selection_active_muted: u32,
    selection_hover: u32,
    tab_selected_active: u32,
    toggle_off_bg: u32,
    scrollbar_track: u32,
    scrollbar_thumb: u32,
    scrollbar_thumb_hover: u32,
}

impl ThemeColors {
    const DARK: Self = Self::new(ThemeMode::Dark);
    const LIGHT: Self = Self::new(ThemeMode::Light);

    const fn new(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                main_window_bg: 0x26282cff,
                main_window_border: 0x33353bff,
                surface_border: 0x191a1cff,
                main_window_tab_selected_bg: 0x191a1cff,
                editor_bg: 0x191a1cff,
                editor_bg_inline: 0x212326ff,
                editor_border: 0x26282cff,
                editor_text: 0xbcbec4ff,
                tool_window_bg: 0x191a1cff,
                tool_window_border: 0x26282cff,
                popup_bg: 0x26282cff,
                popup_border: 0x33353bff,
                popup_completion_match_text: 0x538af9ff,
                dialog_bg_inline: 0x212326ff,
                dialog_border: 0x26282cff,
                table_stripe: 0x212326ff,
                user_message_bg: 0x33353bff,
                text_default: 0xd1d3d9ff,
                text_muted: 0x9fa2a8ff,
                text_disabled: 0x4c4f56ff,
                text_over_accent: 0xffffffff,
                text_error: 0xf57e84ff,
                text_success: 0x6db083ff,
                text_warning: 0xd59637ff,
                text_link: 0x71a1feff,
                control_error_bg: 0xc54e58ff,
                control_success_bg: 0x338555ff,
                control_warning_bg: 0xa56906ff,
                transparent: 0x191a1c00,
                control_border: 0x40434aff,
                control_bg_raised: 0x26282cff,
                control_bg_small: 0x40434aff,
                control_brand_bg: 0x3871e1ff,
                control_brand_border: 0x3871e1ff,
                button_bg: 0x191a1c00,
                filled_hover_overlay: 0x00000019,
                filled_pressed_overlay: 0x00000028,
                toolbar_hover: 0xffffff17,
                toolbar_pressed: 0xffffff29,
                selection_active: 0x2a4371ff,
                selection_active_muted: 0x233558ff,
                selection_hover: 0xffffff10,
                tab_selected_active: 0x233558ff,
                toggle_off_bg: 0xffffff3b,
                scrollbar_track: 0x80808000,
                scrollbar_thumb: 0x80808059,
                scrollbar_thumb_hover: 0x8080808c,
            },
            ThemeMode::Light => Self {
                main_window_bg: 0xe9eaeeff,
                main_window_border: 0xd1d3d9ff,
                surface_border: 0xffffffff,
                main_window_tab_selected_bg: 0xffffffff,
                editor_bg: 0xffffffff,
                editor_bg_inline: 0xf7f8f9ff,
                editor_border: 0xe9eaeeff,
                editor_text: 0x080808ff,
                tool_window_bg: 0xffffffff,
                tool_window_border: 0xe9eaeeff,
                popup_bg: 0xffffffff,
                popup_border: 0xe9eaeeff,
                popup_completion_match_text: 0x2f5eb9ff,
                dialog_bg_inline: 0xffffffff,
                dialog_border: 0xe9eaeeff,
                table_stripe: 0xffffffff,
                user_message_bg: 0xe9eaeeff,
                text_default: 0x000000ff,
                text_muted: 0x5f6269ff,
                text_disabled: 0x9fa2a8ff,
                text_over_accent: 0xffffffff,
                text_error: 0xc54e58ff,
                text_success: 0x338555ff,
                text_warning: 0xa56906ff,
                text_link: 0x2f5eb9ff,
                control_error_bg: 0xe4656eff,
                control_success_bg: 0x4e9d6cff,
                control_warning_bg: 0xc28013ff,
                transparent: 0xffffff00,
                control_border: 0xd1d3d9ff,
                control_bg_raised: 0xffffffff,
                control_bg_small: 0xdddfe4ff,
                control_brand_bg: 0x3871e1ff,
                control_brand_border: 0x3871e1ff,
                button_bg: 0xffffffff,
                filled_hover_overlay: 0x00000012,
                filled_pressed_overlay: 0x00000020,
                toolbar_hover: 0x00000012,
                toolbar_pressed: 0x00000020,
                selection_active: 0xd0dffeff,
                selection_active_muted: 0xe3ebfeff,
                selection_hover: 0x00000008,
                tab_selected_active: 0xe3ebfeff,
                toggle_off_bg: 0x00000030,
                scrollbar_track: 0x80808000,
                scrollbar_thumb: 0x73737333,
                scrollbar_thumb_hover: 0x73737347,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    colors: &'static ThemeColors,
}

impl Palette {
    pub fn new(mode: ThemeMode) -> Self {
        let colors = match mode {
            ThemeMode::Dark => &ThemeColors::DARK,
            ThemeMode::Light => &ThemeColors::LIGHT,
        };
        Self { colors }
    }

    pub fn chrome(&self) -> Hsla {
        rgba(self.colors.main_window_bg).into()
    }

    pub fn surface_border(&self) -> Hsla {
        rgba(self.colors.surface_border).into()
    }

    pub fn tab_selected(&self) -> Hsla {
        rgba(self.colors.main_window_tab_selected_bg).into()
    }

    pub fn background(&self) -> Hsla {
        rgba(self.colors.editor_bg).into()
    }

    pub fn sidebar(&self) -> Hsla {
        rgba(self.colors.tool_window_bg).into()
    }

    pub fn input(&self) -> Hsla {
        rgba(self.colors.editor_bg_inline).into()
    }

    pub fn bubble(&self) -> Hsla {
        rgba(self.colors.user_message_bg).into()
    }

    pub fn foreground(&self) -> Hsla {
        rgba(self.colors.text_default).into()
    }

    pub fn muted(&self) -> Hsla {
        rgba(self.colors.text_muted).into()
    }

    pub fn border(&self) -> Hsla {
        rgba(self.colors.editor_border).into()
    }

    pub fn hover(&self) -> Hsla {
        rgba(self.colors.toolbar_hover).into()
    }

    pub fn pressed(&self) -> Hsla {
        rgba(self.colors.toolbar_pressed).into()
    }

    pub fn danger(&self) -> Hsla {
        rgba(self.colors.text_error).into()
    }
}

pub fn apply(appearance: Appearance, cx: &mut App) {
    let native = match appearance {
        Appearance::System => None,
        Appearance::Light => Some(WindowAppearance::Light),
        Appearance::Dark => Some(WindowAppearance::Dark),
    };
    cx.set_window_appearance(native);
    let mode = native.unwrap_or_else(|| cx.window_appearance()).into();
    sync(mode, cx);
}

pub fn sync(mode: ThemeMode, cx: &mut App) {
    let theme = Theme::global(cx);
    let font_family = theme.font_family.clone();
    let font_size = theme.font_size;
    let mono_font_family = theme.mono_font_family.clone();
    let mono_font_size = theme.mono_font_size;
    Theme::change(mode, None, cx);
    let p = Palette::new(mode);
    Theme::update(cx, |theme| {
        theme.font_family = font_family;
        theme.font_size = font_size;
        theme.mono_font_family = mono_font_family;
        theme.mono_font_size = mono_font_size;
        theme.radius = CONTROL_RADIUS;
        theme.radius_lg = SURFACE_RADIUS;
        let source = p.colors;
        let color = |value| Hsla::from(rgba(value));
        let filled_hover = |base: Hsla| base.blend(color(source.filled_hover_overlay));
        let filled_pressed = |base: Hsla| base.blend(color(source.filled_pressed_overlay));
        let foreground = p.foreground();
        let editor_text = color(source.editor_text);
        let selection = color(source.selection_active);
        let row_hover = color(source.selection_hover);
        let transparent = color(source.transparent);

        let colors = &mut theme.colors;
        colors.background = p.background();
        colors.foreground = foreground;
        colors.border = color(source.popup_border);
        colors.popover = color(source.popup_bg);
        colors.popover_foreground = foreground;
        colors.group_box = color(source.dialog_bg_inline);
        colors.group_box_foreground = foreground;
        colors.title_bar = p.chrome();
        colors.title_bar_border = transparent;
        colors.status_bar = p.chrome();
        colors.status_bar_border = transparent;
        colors.window_border = color(source.main_window_border);

        colors.sidebar = p.sidebar();
        colors.sidebar_foreground = foreground;
        colors.sidebar_border = color(source.tool_window_border);
        colors.sidebar_accent = selection;
        colors.sidebar_accent_foreground = foreground;
        colors.sidebar_primary = color(source.control_brand_bg);
        colors.sidebar_primary_foreground = color(source.text_over_accent);
        colors.list = p.sidebar();
        colors.list_head = p.sidebar();
        colors.list_even = p.sidebar();
        colors.list_hover = row_hover;
        colors.list_active = selection;
        colors.list_active_border = selection;
        colors.list_highlight_foreground = color(source.popup_completion_match_text);
        colors.table = p.sidebar();
        colors.table_head = p.sidebar();
        colors.table_head_foreground = foreground;
        colors.table_even = color(source.table_stripe);
        colors.table_row_border = color(source.dialog_border);
        colors.table_hover = row_hover;
        colors.table_active = selection;
        colors.table_active_border = selection;
        colors.tab_bar = p.background();
        colors.tab = p.background();
        colors.tab_foreground = p.muted();
        colors.tab_active = color(source.tab_selected_active);
        colors.tab_active_foreground = foreground;

        colors.muted = color(source.control_bg_small);
        colors.muted_foreground = color(source.text_disabled);
        colors.accent = p.hover();
        colors.accent_foreground = foreground;
        colors.input = color(source.control_border);
        colors.ring = color(source.control_brand_border);
        colors.caret = editor_text;
        colors.selection = color(source.selection_active_muted);
        colors.switch = color(source.toggle_off_bg);
        colors.switch_thumb = color(source.text_over_accent);
        colors.primary = color(source.control_brand_bg);
        colors.primary_foreground = color(source.text_over_accent);
        colors.primary_hover = filled_hover(colors.primary);
        colors.primary_active = filled_pressed(colors.primary);
        colors.secondary = color(source.control_bg_raised);
        colors.secondary_foreground = foreground;
        colors.secondary_hover = colors.secondary.blend(p.hover());
        colors.secondary_active = colors.secondary.blend(p.pressed());
        colors.button = color(source.button_bg);
        colors.button_foreground = foreground;
        colors.button_hover =
            if mode.is_dark() { p.hover() } else { colors.button.blend(p.hover()) };
        colors.button_active = p.pressed();
        colors.button_primary = colors.primary;
        colors.button_primary_foreground = colors.primary_foreground;
        colors.button_primary_hover = colors.primary_hover;
        colors.button_primary_active = colors.primary_active;
        colors.button_secondary = colors.secondary;
        colors.button_secondary_foreground = colors.secondary_foreground;
        colors.button_secondary_hover = colors.secondary_hover;
        colors.button_secondary_active = colors.secondary_active;

        colors.danger = p.danger();
        colors.success = color(source.text_success);
        colors.warning = color(source.text_warning);
        colors.info = color(source.text_link);
        colors.button_danger = color(source.control_error_bg);
        colors.button_success = color(source.control_success_bg);
        colors.button_warning = color(source.control_warning_bg);
        colors.button_info = colors.primary;
        colors.button_danger_foreground = colors.primary_foreground;
        colors.button_success_foreground = colors.primary_foreground;
        colors.button_warning_foreground = colors.primary_foreground;
        colors.button_info_foreground = colors.primary_foreground;
        colors.button_danger_hover = filled_hover(colors.button_danger);
        colors.button_success_hover = filled_hover(colors.button_success);
        colors.button_warning_hover = filled_hover(colors.button_warning);
        colors.button_info_hover = colors.primary_hover;
        colors.button_danger_active = filled_pressed(colors.button_danger);
        colors.button_success_active = filled_pressed(colors.button_success);
        colors.button_warning_active = filled_pressed(colors.button_warning);
        colors.button_info_active = colors.primary_active;
        colors.link = color(source.text_link);
        colors.link_hover = colors.link;
        colors.link_active = colors.link;
        colors.scrollbar = color(source.scrollbar_track);
        colors.scrollbar_thumb = color(source.scrollbar_thumb);
        colors.scrollbar_thumb_hover = color(source.scrollbar_thumb_hover);

        let highlight = &mut Arc::make_mut(&mut theme.highlight_theme).style;
        highlight.editor_background = Some(p.background());
        highlight.editor_foreground = Some(editor_text);
        highlight.editor_gutter_background = Some(p.background());
        highlight.editor_line_number = Some(p.muted());
        highlight.editor_active_line_number = Some(editor_text);
        highlight.editor_active_line = Some(row_hover);
        highlight.editor_invisible = Some(p.border());
    });
}
