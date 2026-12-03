use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

use gpui_kit::component::Sizable;
use gpui_kit::component::avatar::Avatar;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{Global, RenderImage, SharedString};
use image::imageops::FilterType;
use image::{DynamicImage, Frame, ImageError, ImageFormat, ImageReader, ImageResult, Limits};

const AVATAR_SIZE: u32 = 256;
const MAX_IMAGE_DIMENSION: u32 = 8192;

#[derive(Debug, Default)]
pub struct UserAvatar {
    nickname: SharedString,
    identicon: Option<Arc<RenderImage>>,
    uploaded: Option<Arc<RenderImage>>,
}

impl Global for UserAvatar {}

impl UserAvatar {
    pub const FILE_NAME: &'static str = "avatar.png";

    pub fn load(nickname: impl Into<SharedString>, root_dir: impl AsRef<Path>) -> Self {
        let mut avatar = Self::default();
        avatar.set_nickname(nickname);
        let path = root_dir.as_ref().join(Self::FILE_NAME);
        match read_image(&path) {
            Ok(image) => avatar.set_image(render_image(image)),
            Err(ImageError::IoError(error)) if error.kind() == ErrorKind::NotFound => {},
            Err(error) => tracing::warn!(%error, path = %path.display(), "无法读取头像"),
        }
        avatar
    }

    pub fn save(
        source: impl AsRef<Path>,
        destination: impl AsRef<Path>,
    ) -> ImageResult<Arc<RenderImage>> {
        let image =
            read_image(source)?.resize_to_fill(AVATAR_SIZE, AVATAR_SIZE, FilterType::Triangle);
        image.save_with_format(destination, ImageFormat::Png)?;
        Ok(render_image(image))
    }

    pub fn set_nickname(&mut self, nickname: impl Into<SharedString>) {
        let nickname = nickname.into();
        self.identicon = generate_identicon(nickname.trim());
        self.nickname = nickname;
    }

    pub fn set_image(&mut self, image: impl Into<Arc<RenderImage>>) {
        self.uploaded = Some(image.into());
    }

    pub fn nickname(&self) -> &SharedString {
        &self.nickname
    }

    pub fn element(&self) -> Avatar {
        Avatar::new()
            .xsmall()
            .when(!self.nickname.trim().is_empty(), |avatar| avatar.name(self.nickname.clone()))
            .when_some(self.uploaded.as_ref().or(self.identicon.as_ref()).cloned(), Avatar::src)
    }
}

fn read_image(path: impl AsRef<Path>) -> ImageResult<DynamicImage> {
    let mut reader = ImageReader::open(path)
        .map_err(ImageError::IoError)?
        .with_guessed_format()
        .map_err(ImageError::IoError)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    reader.limits(limits);
    reader.decode()
}

fn render_image(image: DynamicImage) -> Arc<RenderImage> {
    let mut pixels = image.into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new([Frame::new(pixels)]))
}

fn generate_identicon(_nickname: &str) -> Option<Arc<RenderImage>> {
    None
}
