use agent_client_protocol::v1::schema::{
    AudioContent, ContentBlock, EmbeddedResource, EmbeddedResourceResource, ImageContent,
    ResourceLink,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rig::message::{AudioMediaType, DocumentMediaType, ImageMediaType, MimeType, UserContent};

pub fn into_user_contents(contents: impl IntoIterator<Item = ContentBlock>) -> Vec<UserContent> {
    contents
        .into_iter()
        .filter_map(|block| match block {
            ContentBlock::Text(content) => Some(UserContent::text(content.text)),
            ContentBlock::Image(content) => Some(image_into_user_content(content)),
            ContentBlock::Audio(content) => Some(audio_into_user_content(content)),
            ContentBlock::ResourceLink(content) => Some(resource_link_into_user_content(content)),
            ContentBlock::Resource(content) => Some(resource_into_user_content(content)),
            _ => None,
        })
        .collect()
}

fn image_into_user_content(content: ImageContent) -> UserContent {
    UserContent::image_base64(
        content.data,
        ImageMediaType::from_mime_type(&content.mime_type),
        None,
    )
}

fn audio_into_user_content(content: AudioContent) -> UserContent {
    UserContent::audio_base64(content.data, AudioMediaType::from_mime_type(&content.mime_type))
}

fn resource_link_into_user_content(content: ResourceLink) -> UserContent {
    let media_type = content.mime_type.as_deref().and_then(DocumentMediaType::from_mime_type);
    let content = match &content.description {
        Some(desc) => format!("[{}]({}): {}", content.name, content.uri, desc),
        None => format!("[{}]({})", content.name, content.uri),
    };
    UserContent::document_text(content, media_type)
}

fn resource_into_user_content(content: EmbeddedResource) -> UserContent {
    match content.resource {
        EmbeddedResourceResource::TextResourceContents(text) => UserContent::document_text(
            text.text,
            text.mime_type.as_deref().and_then(DocumentMediaType::from_mime_type),
        ),
        EmbeddedResourceResource::BlobResourceContents(blob) => {
            let media_type = blob.mime_type.as_deref().and_then(DocumentMediaType::from_mime_type);

            // PDF 需要保持 base64 encode之后的形式, 其他类型需要使用明文来让 AI 模型阅读
            match media_type {
                Some(DocumentMediaType::PDF) => UserContent::document_base64(blob.blob, media_type),
                _ => match STANDARD.decode(&blob.blob) {
                    Ok(bytes) => {
                        let text = String::from_utf8_lossy(&bytes).into_owned();
                        UserContent::document_text(text, media_type)
                    },
                    Err(_) => UserContent::document_base64(blob.blob, media_type),
                },
            }
        },
        _ => UserContent::text("Attached resource of unsupported type"),
    }
}
