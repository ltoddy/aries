use std::sync::Arc;

use gpui_kit::component::Sizable;
use gpui_kit::component::avatar::Avatar;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{Global, RenderImage, SharedString};

pub struct UserAvatar {
    nickname: SharedString,
    image: Option<Arc<RenderImage>>,
}

impl Global for UserAvatar {}

impl UserAvatar {
    pub fn new(nickname: SharedString) -> Self {
        let image = generate_identicon(nickname.trim());
        Self { nickname, image }
    }

    pub fn nickname(&self) -> &SharedString {
        &self.nickname
    }

    pub fn element(&self) -> Avatar {
        Avatar::new()
            .xsmall()
            .when(!self.nickname.trim().is_empty(), |avatar| avatar.name(self.nickname.clone()))
            .when_some(self.image.clone(), Avatar::src)
    }
}

fn generate_identicon(_nickname: &str) -> Option<Arc<RenderImage>> {
    None
}
