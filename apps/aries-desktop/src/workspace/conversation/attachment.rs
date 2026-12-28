use std::sync::Arc;

use agent_client_protocol::v1::schema::{ContentBlock, EmbeddedResourceResource};
use gpui_kit::assets::IconName;
use gpui_kit::base::SelectableText;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, WindowExt};
use gpui_kit::*;

use crate::i18n::conversation as text;
use crate::workspace::SessionView;
use crate::workspace::conversation::text::file_button;
use crate::workspace::files::OpenFile;
use crate::workspace::settings::palette::Palette;

#[derive(Debug)]
struct AttachmentInfo<'a> {
    name: &'a str,
    kind: &'static str,
    icon: IconName,
    mime_type: Option<&'a str>,
    uri: Option<&'a str>,
    description: Option<&'a str>,
}

impl<'a> From<&'a ContentBlock> for AttachmentInfo<'a> {
    fn from(content: &'a ContentBlock) -> Self {
        match content {
            ContentBlock::Image(image) => Self {
                name: file_name(image.uri.as_deref().unwrap_or_default(), text::image()),
                kind: text::image(),
                icon: IconName::Image,
                mime_type: Some(&image.mime_type),
                uri: image.uri.as_deref(),
                description: None,
            },
            ContentBlock::Audio(audio) => Self {
                name: text::audio(),
                kind: text::audio(),
                icon: IconName::FileMusic,
                mime_type: Some(&audio.mime_type),
                uri: None,
                description: None,
            },
            ContentBlock::ResourceLink(resource) => Self {
                name: resource
                    .title
                    .as_deref()
                    .filter(|title| !title.trim().is_empty())
                    .or_else(|| {
                        (!resource.name.trim().is_empty()).then_some(resource.name.as_str())
                    })
                    .unwrap_or_else(|| file_name(&resource.uri, text::resource_link())),
                kind: text::resource_link(),
                icon: IconName::Link,
                mime_type: resource.mime_type.as_deref(),
                uri: Some(&resource.uri),
                description: resource.description.as_deref(),
            },
            ContentBlock::Resource(resource) => {
                let (uri, mime_type, icon) = match &resource.resource {
                    EmbeddedResourceResource::TextResourceContents(resource) => {
                        (resource.uri.as_str(), resource.mime_type.as_deref(), IconName::FileText)
                    },
                    EmbeddedResourceResource::BlobResourceContents(resource) => {
                        (resource.uri.as_str(), resource.mime_type.as_deref(), IconName::File)
                    },
                    _ => ("", None, IconName::File),
                };
                Self {
                    name: file_name(uri, text::resource()),
                    kind: text::resource(),
                    icon,
                    mime_type,
                    uri: Some(uri),
                    description: None,
                }
            },
            _ => Self {
                name: text::attachment(),
                kind: text::attachment(),
                icon: IconName::Paperclip,
                mime_type: None,
                uri: None,
                description: None,
            },
        }
    }
}

fn file_name<'a>(uri: &'a str, fallback: &'a str) -> &'a str {
    uri.split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('/')
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(fallback)
}

pub fn resource_uri(content: &ContentBlock) -> Option<&str> {
    match content {
        ContentBlock::ResourceLink(resource) => Some(&resource.uri),
        ContentBlock::Resource(resource) => match &resource.resource {
            EmbeddedResourceResource::TextResourceContents(resource) => Some(&resource.uri),
            EmbeddedResourceResource::BlobResourceContents(resource) => Some(&resource.uri),
            _ => None,
        },
        _ => None,
    }
}

#[derive(IntoElement)]
pub struct Attachment {
    id: SharedString,
    text: AttachmentText,
    icon: IconName,
    image: Option<Arc<Image>>,
    palette: Palette,
    uri: Option<String>,
    session: Option<WeakEntity<SessionView>>,
}

impl Attachment {
    pub fn from_content(
        message_index: usize,
        attachment_index: usize,
        content: &ContentBlock,
        image: Option<Arc<Image>>,
        p: Palette,
    ) -> Self {
        let info = AttachmentInfo::from(content);
        let subtitle = info
            .mime_type
            .filter(|mime_type| !mime_type.is_empty())
            .map(|mime_type| text::media_type(info.kind, mime_type))
            .unwrap_or_else(|| info.kind.into());
        let details = [Some(info.name), Some(subtitle.as_str()), info.uri, info.description]
            .into_iter()
            .flatten()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let details = SharedString::from(details);
        Attachment::new(
            SharedString::from(format!("attachment:{message_index}:{attachment_index}")),
            AttachmentText::new(
                text::attachment_label(info.kind, info.name),
                info.name.to_owned(),
                subtitle,
                details,
            ),
            info.icon,
            image,
            p,
        )
        .with_uri(resource_uri(content).map(str::to_owned))
    }

    pub fn with_session(mut self, session: WeakEntity<SessionView>) -> Self {
        self.session = Some(session);
        self
    }

    fn with_uri(mut self, uri: Option<String>) -> Self {
        self.uri = uri;
        self
    }

    fn new(
        id: SharedString,
        text: AttachmentText,
        icon: IconName,
        image: Option<Arc<Image>>,
        palette: Palette,
    ) -> Self {
        Self { id, text, icon, image, palette, uri: None, session: None }
    }
}

struct AttachmentText {
    label: String,
    name: String,
    subtitle: String,
    details: SharedString,
}

impl AttachmentText {
    fn new(label: String, name: String, subtitle: String, details: SharedString) -> Self {
        Self { label, name, subtitle, details }
    }
}

impl RenderOnce for Attachment {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, text, icon, image, palette: p, uri, session } = self;
        let open = session.and_then(|session| {
            let view = session.upgrade()?;
            let target =
                OpenFile::from_location(view.read(cx).execution().directory(), uri.as_deref()?)?;
            Some(
                file_button(
                    SharedString::from(format!("{id}:open-file")),
                    text::open().into(),
                    target,
                    session,
                )
                .accessibility_label(text::open_attachment(&text.name)),
            )
        });
        let AttachmentText { label, name, subtitle, details } = text;
        let preview_action = image.as_ref().map(|image| {
            preview_action("preview-attachment", name.clone().into(), image.clone())
                .xsmall()
                .label(text::preview())
        });
        let preview = match image {
            Some(image) => image_preview_button(
                "preview-attachment-image",
                name.clone().into(),
                image.clone(),
                thumbnail(image, cx, move || Icon::new(icon).size_6().into_any_element()),
            )
            .size_10()
            .into_any_element(),
            None => Icon::new(icon).size_6().into_any_element(),
        };
        attachment_card(
            id,
            div()
                .size_10()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .text_color(p.muted())
                .child(preview),
            attachment_name(SelectableText::new("attachment-name", name))
                .font_weight(FontWeight::MEDIUM),
            attachment_subtitle(p)
                .mt_1()
                .truncate()
                .child(SelectableText::new("attachment-subtitle", subtitle)),
            p,
            cx,
        )
        .aria_label(label)
        .w(rems(15.))
        .px_2()
        .py_1()
        .tooltip(move |window, cx| {
            let details = details.clone();
            Tooltip::element(move |_, _| {
                div().max_w(rems(30.)).whitespace_normal().child(details.clone())
            })
            .build(window, cx)
        })
        .children(preview_action)
        .children(open)
    }
}

pub fn attachment_card(
    id: impl Into<ElementId>,
    preview: impl IntoElement,
    name: impl IntoElement,
    subtitle: impl IntoElement,
    p: Palette,
    cx: &App,
) -> Stateful<Div> {
    div()
        .id(id)
        .max_w_full()
        .min_w_0()
        .rounded(cx.theme().radius)
        .bg(p.bubble())
        .flex()
        .items_center()
        .gap_2()
        .child(preview)
        .child(div().flex_1().min_w_0().child(name).child(subtitle))
}

pub fn attachment_name(name: impl IntoElement) -> Div {
    div().truncate().text_sm().child(name)
}

pub fn attachment_subtitle(p: Palette) -> Div {
    div().text_xs().text_color(p.muted())
}

pub fn image_preview_button(
    id: impl Into<ElementId>,
    name: SharedString,
    image: Arc<Image>,
    thumbnail: impl IntoElement,
) -> Button {
    preview_action(id, name, image).p_0().tooltip(text::preview()).child(thumbnail)
}

fn preview_action(id: impl Into<ElementId>, name: SharedString, image: Arc<Image>) -> Button {
    Button::new(id).ghost().accessibility_label(text::preview_image(&name)).on_click(
        move |_, window, cx| {
            cx.stop_propagation();
            open_image_preview(name.clone(), image.clone(), window, cx);
        },
    )
}

pub fn open_image_preview(
    name: SharedString,
    image: Arc<Image>,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_dialog(cx, move |dialog, window, _| {
        let image = image.clone();
        dialog
            .title(div().min_w_0().pr_6().truncate().child(name.clone()))
            .centered()
            .width(rems(44.).to_pixels(window.rem_size()))
            .content(move |content, window, _| {
                content
                    .min_h_0()
                    .h((window.viewport_size().height * 0.65)
                        .min(rems(32.).to_pixels(window.rem_size())))
                    .child(
                        img(image.clone())
                            .size_full()
                            .object_fit(ObjectFit::Contain)
                            .with_fallback(|| {
                                div()
                                    .size_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(text::image_load_failed())
                                    .into_any_element()
                            }),
                    )
            })
    });
}

pub fn thumbnail(
    image: Arc<Image>,
    cx: &App,
    fallback: impl Fn() -> AnyElement + 'static,
) -> AnyElement {
    img(image)
        .size_10()
        .rounded(cx.theme().radius)
        .object_fit(ObjectFit::Contain)
        .with_fallback(fallback)
        .into_any_element()
}
