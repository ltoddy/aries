use std::fs;
use std::io::{Cursor, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{Image, ImageFormat};
use image::ImageReader;

use crate::workspace::files::file_view::MAX_FILE_BYTES;
use crate::workspace::files::file_view::document::{
    FileContent, FileDocument, ReadFileError, open_regular_file,
};
use crate::workspace::git::GitWatch;

pub struct ImageDocument {
    pub image: Arc<Image>,
    pub label: &'static str,
    pub bytes: usize,
    pub dimensions: Option<(u32, u32)>,
}

impl ImageDocument {
    fn new(format: ImageFormat, bytes: Vec<u8>) -> Self {
        let dimensions = ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .ok()
            .and_then(|reader| reader.into_dimensions().ok())
            .filter(|(width, height)| *width > 0 && *height > 0);
        let length = bytes.len();
        Self {
            image: Arc::new(Image::from_bytes(format, bytes)),
            label: image_label(format),
            bytes: length,
            dimensions,
        }
    }
}

fn image_label(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "PNG",
        ImageFormat::Jpeg => "JPEG",
        ImageFormat::Webp => "WebP",
        ImageFormat::Gif => "GIF",
        ImageFormat::Svg => "SVG",
        ImageFormat::Bmp => "BMP",
        ImageFormat::Tiff => "TIFF",
        ImageFormat::Ico => "ICO",
        ImageFormat::Pnm => "PNM",
    }
}

fn is_bmp(bytes: &[u8]) -> bool {
    let Some(size) = bytes.get(14..18).and_then(|size| <[u8; 4]>::try_from(size).ok()) else {
        return false;
    };
    bytes.starts_with(b"BM")
        && bytes.get(6..10).is_some_and(|reserved| reserved.iter().all(|byte| *byte == 0))
        && matches!(u32::from_le_bytes(size), 12 | 40 | 52 | 56 | 64 | 108 | 124)
}

fn image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(ImageFormat::Png);
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some(ImageFormat::Jpeg);
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some(ImageFormat::Gif);
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12).is_some_and(|chunk| chunk == b"WEBP") {
        return Some(ImageFormat::Webp);
    }
    if bytes.starts_with(b"II\x2a\x00") || bytes.starts_with(b"MM\x00\x2a") {
        return Some(ImageFormat::Tiff);
    }
    if bytes.starts_with(&[0x00, 0x00, 0x01, 0x00])
        && bytes.get(4..6).is_some_and(|count| count.iter().any(|byte| *byte != 0))
    {
        return Some(ImageFormat::Ico);
    }
    if is_bmp(bytes) {
        return Some(ImageFormat::Bmp);
    }
    None
}

pub fn read_file(path: impl AsRef<Path>) -> Result<FileContent, ReadFileError> {
    let path = path.as_ref();
    read_file_with_identity(path).1
}

pub fn read_file_with_identity(
    path: impl AsRef<Path>,
) -> (Option<PathBuf>, Result<FileContent, ReadFileError>) {
    let path = path.as_ref();
    match fs::canonicalize(path).map_err(ReadFileError::io) {
        Ok(location) => {
            let result = read_resolved_file(&location);
            (Some(location), result)
        },
        Err(error) => (GitWatch::file_identity(path), Err(error)),
    }
}

fn read_resolved_file(location: impl AsRef<Path>) -> Result<FileContent, ReadFileError> {
    let location = location.as_ref();
    let file = open_regular_file(location)?;
    let metadata = file.metadata().map_err(ReadFileError::io)?;
    if metadata.len() > MAX_FILE_BYTES {
        return Err(ReadFileError::too_large());
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes).map_err(ReadFileError::io)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(ReadFileError::too_large());
    }
    if let Some(format) = image_format(&bytes) {
        return Ok(FileContent::image(ImageDocument::new(format, bytes)));
    }
    let mut document = FileDocument::new(location, bytes)?;
    document.metadata = metadata;
    Ok(FileContent::text(document))
}
